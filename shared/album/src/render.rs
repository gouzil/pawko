//! Native rendering of bounded, caller-authorized album copies. This performs no file I/O.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use crate::services::{album_exporter, AlbumBinding};

#[derive(Debug, PartialEq, Eq)]
pub enum RenderError { InvalidPhoto, InvalidCount, InvalidCover, IncompatibleBinding }

pub fn render_album(photos: &[&[u8]], cover: usize, binding: &AlbumBinding) -> Result<Vec<u8>, RenderError> {
    if photos.is_empty() || photos.len()>60 || photos.iter().try_fold(0usize,|n,p|n.checked_add(p.len())).map_or(true,|n|n>6*1024*1024) { return Err(RenderError::InvalidCount); }
    if cover==0 || cover>photos.len() { return Err(RenderError::InvalidCover); }
    if album_exporter(&binding.package).as_ref()!=Some(binding) { return Err(RenderError::IncompatibleBinding); }
    let mut kinds=Vec::with_capacity(photos.len());
    for photo in photos {
        kinds.push(if photo.starts_with(b"\x89PNG\r\n\x1a\n") { "png" }
            else if photo.starts_with(&[0xff,0xd8,0xff]) { "jpeg" }
            else { return Err(RenderError::InvalidPhoto); });
    }
    let mut html=String::from("<!doctype html><html lang=zh><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><meta http-equiv=Content-Security-Policy content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\"><title>旅行相册</title><style>body{max-width:780px;margin:3em auto;padding:1rem;background:#faf8f3;color:#163f39;font:18px/1.8 system-ui}img{width:100%;border-radius:16px}div{display:inline-block;vertical-align:top;width:46%;margin:2%}figure{margin:1em 0}</style><h1>旅行相册</h1>");
    html.push_str(&format!("<header>封面 · 第 {cover} 张</header>"));
    for position in 0..photos.len() {
        let index=if position==0 {cover-1} else if position<cover {position-1} else {position};
        let number=index+1;
        let item=format!("<img alt=\"第 {number} 张\" src=\"data:image/{};base64,{}\">",kinds[index],STANDARD.encode(photos[index]));
        match binding.package.as_str() {
            "画册"=>html.push_str(&format!("<figure>{item}<figcaption>旅行 · {number}</figcaption></figure>")),
            "紧凑"=>html.push_str(&format!("<div>{item}<small>#{number}</small></div>")),
            _=>return Err(RenderError::IncompatibleBinding),
        }
    }
    html.push_str("</html>");Ok(html.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_both_bound_layouts_and_rejects_invalid_input() {
        let red=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
        let blue=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
        let photos=[red.as_slice(),blue.as_slice()];
        for name in ["画册","紧凑"] {
            let binding=album_exporter(name).unwrap();
            let html=String::from_utf8(render_album(&photos,2,&binding).unwrap()).unwrap();
            assert!(html.find(&STANDARD.encode(&blue)).unwrap()<html.find(&STANDARD.encode(&red)).unwrap());
            assert!(html.contains(if name=="画册" {"<figcaption>旅行 · 2</figcaption>"} else {"<small>#2</small>"}));
        }
        let mut bad=album_exporter("画册").unwrap();bad.interface_version+=1;
        assert_eq!(render_album(&photos,2,&bad),Err(RenderError::IncompatibleBinding));
        assert_eq!(render_album(&photos,3,&album_exporter("画册").unwrap()),Err(RenderError::InvalidCover));
        assert_eq!(render_album(&[b"not image"],1,&album_exporter("画册").unwrap()),Err(RenderError::InvalidPhoto));
    }
}
