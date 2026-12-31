//! Test-only Android frame and PixelCopy observation for one AppView and startup lease.
use std::sync::{Arc,Mutex};
use nsh::{AppView,ComponentContext,proxy::{self,Proxy},jni::{JNIEnv,errors::{Error,Result},objects::{GlobalRef,JObject,JValue}}};
use super::{State,APP,ROOT,RUN_ID,approved,scope};
use pawko_personal_shared::recovery::{StartupOutcome,StartupState,TrustInput};

#[derive(Clone,Copy,PartialEq,Eq)] enum Stage { Layout, Frame, Pixels, Done }
struct Proof { stage:Stage, token:Option<GlobalRef>, bitmap:Option<GlobalRef>, rect:Option<(i32,i32,i32,i32)> }
pub struct HealthMonitor { view:GlobalRef, observer:Arc<Mutex<Option<GlobalRef>>>, attach:Proxy, focus:Proxy, layout:Proxy, frame:Proxy, _pixel:Proxy }

fn call_bool(env:&mut JNIEnv<'_>, object:&JObject<'_>, method:&str)->Result<bool> {
    Ok(env.call_method(object,method,"()Z",&[])?.z()?)
}
fn int(env:&mut JNIEnv<'_>, object:&JObject<'_>, method:&str)->Result<i32> {
    env.call_method(object,method,"()I",&[])?.i()
}
// A fully visible, attached and focused inner view with at least one mounted child.
fn bounds(env:&mut JNIEnv<'_>, view:&JObject<'_>)->Result<Option<(i32,i32,i32,i32)>> {
    if !call_bool(env,view,"isAttachedToWindow")? || !call_bool(env,view,"isShown")?
        || !call_bool(env,view,"hasWindowFocus")? || !call_bool(env,view,"isHardwareAccelerated")?
        || int(env,view,"getWindowVisibility")? != 0 { return Ok(None); }
    let w=int(env,view,"getWidth")?; let h=int(env,view,"getHeight")?;
    if w<=0 || h<=0 || w>2048 || h>2048 || int(env,view,"getChildCount")? == 0 { return Ok(None); }
    let root=env.call_method(view,"getChildAt","(I)Landroid/view/View;",&[JValue::Int(0)])?.l()?;
    if root.is_null() || !env.is_instance_of(&root,"android/view/ViewGroup")? || int(env,&root,"getChildCount")? == 0 {return Ok(None);}
    let rect=env.new_object("android/graphics/Rect","()V",&[])?;
    if !env.call_method(view,"getGlobalVisibleRect","(Landroid/graphics/Rect;)Z",&[JValue::Object(&rect)])?.z()? {return Ok(None);}
    let left=env.get_field(&rect,"left","I")?.i()?; let right=env.get_field(&rect,"right","I")?.i()?;
    let top=env.get_field(&rect,"top","I")?.i()?; let bottom=env.get_field(&rect,"bottom","I")?.i()?;
    if right-left!=w || bottom-top!=h {return Ok(None);}
    let loc=env.new_int_array(2)?;
    env.call_method(view,"getLocationInWindow","([I)V",&[JValue::Object(loc.as_ref())])?;
    let mut xy=[0;2];env.get_int_array_region(&loc,0,&mut xy)?;
    Ok(Some((xy[0],xy[1],w,h)))
}
fn current(env:&mut JNIEnv<'_>,view:&JObject<'_>,p:&Proof)->Result<bool> {
    let Some(saved)=&p.token else{return Ok(false)};
    let token=env.call_method(view,"getWindowToken","()Landroid/os/IBinder;",&[])?.l()?;
    Ok(!token.is_null() && env.is_same_object(saved.as_obj(),&token)? && bounds(env,view)?==p.rect)
}
fn activity<'a>(env:&mut JNIEnv<'a>,view:&JObject<'_>)->Result<JObject<'a>> {
    let mut ctx=env.call_method(view,"getContext","()Landroid/content/Context;",&[])?.l()?;
    for _ in 0..8 {
        if env.is_instance_of(&ctx,"android/app/Activity")? {return Ok(ctx)}
        if !env.is_instance_of(&ctx,"android/content/ContextWrapper")? {break}
        ctx=env.call_method(ctx,"getBaseContext","()Landroid/content/Context;",&[])?.l()?;
        if ctx.is_null(){break}
    }
    Err(Error::NullPtr("no activity for AppView"))
}
fn varied_pixels(env:&mut JNIEnv<'_>,bitmap:&JObject<'_>)->Result<bool> {
    let w=int(env,bitmap,"getWidth")?;let h=int(env,bitmap,"getHeight")?;
    let mut first=None;
    for y in 0..16 {for x in 0..16 {
        let color=env.call_method(bitmap,"getPixel","(II)I",&[JValue::Int((w-1)*x/15),JValue::Int((h-1)*y/15)])?.i()?;
        if let Some(f)=first {if f!=color{return Ok(true)}} else {first=Some(color)}
    }}
    Ok(false)
}
fn finish(state:&Arc<Mutex<State>>)->std::result::Result<(),String> {
    let mut s=state.lock().map_err(|_|"state lock")?;
    if !s.active || s.healthy{return Err("stale view".into())}
    let root=nsh_package::PublicKey::from_base64(ROOT.trim()).map_err(|e|e.to_string())?;
    let approved=approved();let trust_dir=s.trust_dir.clone();
    #[cfg(feature="n06")]
    let runtime=crate::n06::runtime(trust_dir.parent().unwrap());
    #[cfg(not(feature="n06"))]
    let runtime="0.11.1";
    let input=TrustInput{directory:&trust_dir,root:&root,approved:&approved,runtime};
    let State{h,start,lease,status,healthy,..}=&mut *s;
    h.execute(|service|service.finish_start(start,lease,StartupOutcome::Healthy,&input))?;
    let duplicate=h.execute(|service|Ok(service.finish_start(start,lease,StartupOutcome::Healthy,&input)))?;
    if duplicate.is_ok(){return Err("duplicate health accepted".into())}
    if h.execute(|service|service.startup_state(status,APP))? != Some(StartupState::Eligible) {return Err("startup not enabled".into())}
    *healthy=true;
    #[cfg(feature="cross")]
    log::warn!("CROSS_HEALTHY build={} run={RUN_ID}",s.build);
    log::warn!("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY run={RUN_ID}");Ok(())
}

fn observe_layout(
    env: &mut JNIEnv<'_>, view: &JObject<'_>, saved: &Mutex<Option<GlobalRef>>,
    layout: &GlobalRef, focus: &GlobalRef,
) -> Result<()> {
    let observer=env.call_method(view,"getViewTreeObserver","()Landroid/view/ViewTreeObserver;",&[])?.l()?;
    *saved.lock().map_err(|_|Error::NullPtr("observer lock"))?=Some(env.new_global_ref(&observer)?);
    env.call_method(&observer,"addOnGlobalLayoutListener","(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V",&[JValue::Object(layout.as_obj())])?;
    env.call_method(observer,"addOnWindowFocusChangeListener","(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V",&[JValue::Object(focus.as_obj())])?;
    Ok(())
}

impl HealthMonitor {
 pub fn new(context:&ComponentContext, app:&AppView, state:Arc<Mutex<State>>)->Result<Self> {
    context.with_env(|env| {
        let view=app.view().clone();
        let observer_ref:Arc<Mutex<Option<GlobalRef>>>=Arc::new(Mutex::new(None));
        let proof=Arc::new(Mutex::new(Proof{stage:Stage::Layout,token:None,bitmap:None,rect:None}));
        let pixel={let view=view.clone();let proof=proof.clone();let state=state.clone();
            proxy::implement(env,&["android.view.PixelCopy$OnPixelCopyFinishedListener"],move |env,method,args| {
                if method!="onPixelCopyFinished" {return Ok(None)}
                let code=env.get_object_array_element(args,0)?;
                if env.call_method(code,"intValue","()I",&[])?.i()? != 0 {log::warn!("SYNTHETIC_PIXEL_COPY_FAILED run={RUN_ID}");return Ok(None)}
                let mut p=proof.lock().map_err(|_|Error::NullPtr("proof lock"))?;
                if p.stage!=Stage::Pixels || !current(env,view.as_obj(),&p)? {return Ok(None)}
                let Some(bitmap)=&p.bitmap else {return Ok(None)};
                if !varied_pixels(env,bitmap.as_obj())? {log::warn!("SYNTHETIC_PIXEL_EMPTY run={RUN_ID}");return Ok(None)}
                p.stage=Stage::Done;drop(p);
                if let Err(err)=finish(&state) {
                    log::warn!("SYNTHETIC_HEALTH_DENIED: {err} run={RUN_ID}");
                    if option_env!("PAWKO_HEALTH_MODE")==Some("revoke") {
                        let s=state.lock().map_err(|_|Error::NullPtr("state lock"))?;
                        let db=rusqlite::Connection::open_with_flags(s.trust_dir.parent().unwrap().join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
                        let count:i64=db.query_row("SELECT COUNT(*) FROM drafts",[],|row|row.get(0)).unwrap();
                        assert_eq!(count,0);log::warn!("SYNTHETIC_REVOKED_START_ZERO_DRAFT run={RUN_ID}");
                    }
                }
                Ok(None)
            })?};
        let pixel_object=env.new_global_ref(pixel.as_obj())?;
        let frame={let view=view.clone();let proof=proof.clone();let state=state.clone();
            proxy::implement(env,&["java.lang.Runnable"],move |env,method,_| {
                if method!="run" {return Ok(None)}
                let mut p=proof.lock().map_err(|_|Error::NullPtr("proof lock"))?;
                if p.stage!=Stage::Frame || !current(env,view.as_obj(),&p)? {return Ok(None)}
                let (x,y,w,h)=p.rect.ok_or(Error::NullPtr("view rect"))?;
                if option_env!("PAWKO_HEALTH_MODE")==Some("revoke") {
                    let mut s=state.lock().map_err(|_|Error::NullPtr("state lock"))?;
                    if s.h.execute(|service|service.revoke(&scope("version.start"))).is_err(){return Ok(None)}
                    log::warn!("SYNTHETIC_START_REVOKED_BEFORE_PIXEL run={RUN_ID}");
                }
                let bitmap_config=env.get_static_field("android/graphics/Bitmap$Config","ARGB_8888","Landroid/graphics/Bitmap$Config;")?.l()?;
                let bitmap=env.call_static_method("android/graphics/Bitmap","createBitmap","(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",&[JValue::Int(w),JValue::Int(h),JValue::Object(&bitmap_config)])?.l()?;
                let rect=env.new_object("android/graphics/Rect","(IIII)V",&[JValue::Int(x),JValue::Int(y),JValue::Int(x+w),JValue::Int(y+h)])?;
                let activity=activity(env,view.as_obj())?;
                let window=env.call_method(activity,"getWindow","()Landroid/view/Window;",&[])?.l()?;
                let decor=env.call_method(&window,"getDecorView","()Landroid/view/View;",&[])?.l()?;
                let decor_token=env.call_method(decor,"getWindowToken","()Landroid/os/IBinder;",&[])?.l()?;
                let Some(token)=&p.token else{return Ok(None)};
                if decor_token.is_null() || !env.is_same_object(token.as_obj(),&decor_token)? {return Ok(None)}
                let looper=env.call_static_method("android/os/Looper","getMainLooper","()Landroid/os/Looper;",&[])?.l()?;
                let handler=env.new_object("android/os/Handler","(Landroid/os/Looper;)V",&[JValue::Object(&looper)])?;
                p.bitmap=Some(env.new_global_ref(&bitmap)?);p.stage=Stage::Pixels;
                if option_env!("PAWKO_HEALTH_MODE")==Some("badpixel") {env.call_method(&bitmap,"recycle","()V",&[])?;}
                let result=env.call_static_method("android/view/PixelCopy","request","(Landroid/view/Window;Landroid/graphics/Rect;Landroid/graphics/Bitmap;Landroid/view/PixelCopy$OnPixelCopyFinishedListener;Landroid/os/Handler;)V",&[JValue::Object(&window),JValue::Object(&rect),JValue::Object(&bitmap),JValue::Object(pixel_object.as_obj()),JValue::Object(&handler)]);
                if result.is_err() {
                    if env.exception_check()? {env.exception_clear()?;}
                    log::warn!("SYNTHETIC_PIXEL_REQUEST_DENIED run={RUN_ID}");
                    if option_env!("PAWKO_HEALTH_MODE")==Some("badpixel") {
                        let mut s=state.lock().map_err(|_|Error::NullPtr("state lock"))?;
                        let State{h,status,read,..}=&mut *s;
                        assert_eq!(h.execute(|service|service.startup_state(status,APP)).unwrap(),Some(StartupState::Unconfirmed));
                        assert!(h.execute(|service|service.open_draft(read,APP)).unwrap().is_none());
                        log::warn!("SYNTHETIC_PIXEL_FAILURE_UNCONFIRMED_NO_DRAFT run={RUN_ID}");
                    }
                }
                Ok(None)
            })?};
        let frame_object=env.new_global_ref(frame.as_obj())?;
        let layout={let view=view.clone();let proof=proof.clone();
            proxy::implement(env,&["android.view.ViewTreeObserver$OnGlobalLayoutListener"],move |env,method,_| {
                if method!="onGlobalLayout" {return Ok(None)}
                let mut p=proof.lock().map_err(|_|Error::NullPtr("proof lock"))?;
                if p.stage!=Stage::Layout {return Ok(None)}
                let Some(rect)=bounds(env,view.as_obj())? else{return Ok(None)};
                let token=env.call_method(view.as_obj(),"getWindowToken","()Landroid/os/IBinder;",&[])?.l()?;
                if token.is_null(){return Ok(None)}
                let observer=env.call_method(view.as_obj(),"getViewTreeObserver","()Landroid/view/ViewTreeObserver;",&[])?.l()?;
                p.token=Some(env.new_global_ref(token)?);p.rect=Some(rect);p.stage=Stage::Frame;
                env.call_method(observer,"registerFrameCommitCallback","(Ljava/lang/Runnable;)V",&[JValue::Object(frame_object.as_obj())])?;
                env.call_method(view.as_obj(),"invalidate","()V",&[])?;
                Ok(None)
            })?};
        let layout_object=env.new_global_ref(layout.as_obj())?;
        let focus={let state=state.clone();let proof=proof.clone();
            proxy::implement(env,&["android.view.ViewTreeObserver$OnWindowFocusChangeListener"],move |env,method,args| {
                if method=="onWindowFocusChanged" {
                    let focused=env.get_object_array_element(args,0)?;
                    if !env.call_method(focused,"booleanValue","()Z",&[])?.z()? {
                        let mut p=proof.lock().map_err(|_|Error::NullPtr("proof lock"))?;
                        if p.stage!=Stage::Layout {p.stage=Stage::Done;if let Ok(mut s)=state.lock(){s.active=false;s.healthy=false;log::warn!("SYNTHETIC_FOCUS_LOSS_DISABLED run={RUN_ID}");}}
                    }
                }
                Ok(None)
            })?};
        let focus_object=env.new_global_ref(focus.as_obj())?;
        let attach={let view=view.clone();let state=state.clone();let observer_ref=observer_ref.clone();
            let layout_object=layout_object.clone();let focus_object=focus_object.clone();
            proxy::implement(env,&["android.view.View$OnAttachStateChangeListener"],move |env,method,_| {
                if method=="onViewAttachedToWindow" {
                    observe_layout(env,view.as_obj(),&observer_ref,&layout_object,&focus_object)?;
                } else if method=="onViewDetachedFromWindow" {
                    if let Ok(mut s)=state.lock() {s.active=false;s.healthy=false;}
                }
                Ok(None)
            })?};
        env.call_method(view.as_obj(),"addOnAttachStateChangeListener","(Landroid/view/View$OnAttachStateChangeListener;)V",&[JValue::Object(attach.as_obj())])?;
        // The management page can start the verified guest in an already attached view.
        if call_bool(env,view.as_obj(),"isAttachedToWindow")? {
            observe_layout(env,view.as_obj(),&observer_ref,&layout_object,&focus_object)?;
        }
        Ok(Self{view,observer:observer_ref,attach,focus,layout,frame,_pixel:pixel})
    })
 }
}

impl Drop for HealthMonitor {
 fn drop(&mut self) {
    let _=nsh::with_env(|env| {
        env.call_method(self.view.as_obj(),"removeOnAttachStateChangeListener","(Landroid/view/View$OnAttachStateChangeListener;)V",&[JValue::Object(self.attach.as_obj())])?;
        let observer=self.observer.lock().ok().and_then(|v|v.clone());
        if let Some(observer)=observer {
            if call_bool(env,observer.as_obj(),"isAlive")? {
                env.call_method(observer.as_obj(),"removeOnGlobalLayoutListener","(Landroid/view/ViewTreeObserver$OnGlobalLayoutListener;)V",&[JValue::Object(self.layout.as_obj())])?;
                env.call_method(observer.as_obj(),"removeOnWindowFocusChangeListener","(Landroid/view/ViewTreeObserver$OnWindowFocusChangeListener;)V",&[JValue::Object(self.focus.as_obj())])?;
                env.call_method(observer.as_obj(),"unregisterFrameCommitCallback","(Ljava/lang/Runnable;)Z",&[JValue::Object(self.frame.as_obj())])?;
            }
        }
        Ok(())
    });
 }
}
