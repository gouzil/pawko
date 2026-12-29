# M03 受保护会话存储的 Rust 宿主约定

[模块实现](../../../shared/album/src/vault/conversation.rs) 和 [隔离调用样例](../../../shared/album/src/vault/conversation/tests.rs) 位于共用 Rust 库。可信 Mac 宿主使用 `experimental-native-vault` 的 rlib，由其原生 Rust 接线层调度。仅 Rust 接口，静态库和动态库均无新 C 入口。默认构建排除该模块。M03 的 Send 只在仓库中保存一条会话内消息并清空对应草稿，网络投递、对外发送、第三方插件及正式产品写入均未接线。

## 信任边界

- 宿主取得该用户及设备专用的受保护私有目录描述符和随机密钥，使用 NativeVault::open。目录归当前用户，权限 0700，持有原生排他锁。宿主还要串行化凭证变更、读写、撤权、锁屏和最终交付，切换登录或锁定立即停交付并清掉平台展示副本、未发送回调及旧视图。
- 创建 Host 时传入对 NativeVault、Policy、独立 HeadStore 的借用及可变 Authority。主机按系统解锁、身份和授权来源配置 Policy，Authority::current 每次重新取对应凭证及独立版本证据。Session 检查同一登录、授权代次、到期时间、受信版本及范围。只在宿主内构造 Scope，页面上的字符串或成功标志无法作为认证依据。
- 每页的 Scope.user 和 device 与保险库一致。task 为稳定会话标识，resource 为该会话专属资源。会话页 page=conversation，conversation.read 读取单页，conversation.edit 还要求同一范围的 conversation.read。语音页 page=interview，transcript.read 额外要求相同 task 和 resource 的 conversation.read。transcript.write 另需对应的会话读写。转写读写票彼此独立。task.read 与 task_index 只服务任务摘要，不能取得草稿或正文。存储无公共任意加解密或任意路径入口。
- 每个用户和设备的整册有一个独立的宿主 CAS 槽。保留实际传入的整个键，字段为 user、device、page=conversation、action=snapshot.head、task=workspace、resource=conversations_v1。该锚点和 task_index 的元数据锚点用不同键。HeadReader::load 只有受信的首次配置证明可以返回 Ok(None)。丢失、不可用、无法确定、检测到回退一律 Err。HeadStore::advance 只允许持久化的原子比较交换。每次从 Current(v,digest) 先独占 Pending(v+1)，密文同步替换并重读后才可发布 Current(v+1,digest)。每个敏感阶段重新检查登录和授权。Pending 时全部访问阻断。主机须独立保证这一状态不能与文件一起还原，密文和可同时重放的普通文件不能提供该保证。
- 单个快照包含当前会话指针、会话 ID 和范围、各自草稿、消息、原话引用及各自的 Transcript。只交付目标会话的 Page 和 active 标记。子对话只保留来源会话和原消息 ID，读取原话另用来源 View。转写必须单独调用 transcript。全册最多 256 个会话，序列化明文最大 8 MiB，每会话最多 4096 条消息，每条草稿或消息限 16384 字节。此轮每个拆出的会话保存一个原始消息引用。

## Mac 可信原生层调用

```rust
use pawko_album::{
    policy::Scope,
    session::Authority,
    vault::conversation::{Change, Error, Host, View},
};

// Both scopes come from trusted host state. Caller holds the account/session lock.
fn split(host: &mut Host<'_, impl Authority>, main: Scope, child: Scope, message: &str)
    -> Result<u64, Error>
{
    let main_view = View::bind(host, main)?;
    let child_view = View::bind(host, child)?;
    let page = main_view.read(host)?;
    let revision = child_view.apply(host, page.version, Change::Create {
        origin: Some((&main_view, message)),
    })?;
    child_view.apply(host, revision, Change::Select)
}
```

- 首次配置时先绑定主会话编辑视图并显式 initialize，创建第一条处于选中状态的会话，初始整册版本为 1。已配置用户重开后按主机已授权的会话 ID 绑定，读取页面的 active 判断选中位置。完整性出错时无法以初始化覆盖旧目录。
- 各次 apply 与 record 都交回整册新版本。交给调用的版本必须来自编辑开始时展示的快照。Draft 保存选中会话草稿，Send { message_id } 提交该份草稿并同时清空，禁止重复 ID。切换页面用 Select。旧会话迟到的常规草稿或发送在切页后返回 Conflict。原始录音回调持有录音开始时的 View，转写通过 Speech::Append { id, stream, source_order, text } 或 Speech::Phase 依原会话落盘。独立访谈队列复用 Interview::open、Store 的 load 与 commit，在同一事务内暂存校验过的转写，整册 CAS 成功后才返回。重复片段不会再升版。业务不能把当前可见页当录音来源。
- Denied 时清屏和丢弃票据，重新解锁或重授后重新绑定。Conflict 时保留编辑意图，重读、比对和显式解决，禁止把旧请求自动改成新版本。Unknown 会封锁发起视图，丢弃旧句柄并重开，通过消息 ID、草稿及版本检查原提交。Unavailable 涵盖保护缺失、数据不符及 Pending，停写并由可信宿主按独立证据处理。Missing 仅在完整、通过检查的整册中找不到目标时返回。独立锚点与密文同时丢失时，平台必须还能够证明该槽已配置，拒绝再次初始化。
