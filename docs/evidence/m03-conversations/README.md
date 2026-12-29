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

- 首次配置时先绑定主会话编辑视图并显式 initialize，创建第一条处于选中状态的会话，初始整册版本为 1。已配置用户重开后按主机已授权的会话 ID 绑定，读取页面的 active 判断选中位置。完整性出错时无法以初始化覆盖旧目录。为避免暴露未获准会话的标识，重开只对宿主已授权的会话 ID 读取 active，接口没有全册正文枚举。
- 各次 apply 与 record 都交回整册新版本。交给调用的版本必须来自编辑开始时展示的快照。同时需要会话读和编辑授权的操作，由宿主在会话锁内复核。Draft 保存选中会话草稿，Send { message_id } 提交该份草稿并同时清空，禁止重复 ID。切换页面用 Select。旧会话迟到的常规草稿或发送在切页后返回 Conflict。原始录音回调持有录音开始时的 View，转写通过 Speech::Append { id, stream, source_order, text } 或 Speech::Phase 依原会话落盘。独立访谈队列复用 Interview::open、Store 的 load 与 commit，在同一事务内暂存校验过的转写，整册 CAS 成功后才返回。重复片段不会再升版。业务不能把当前可见页当录音来源。
- Denied 时清屏和丢弃票据，重新解锁或重授后重新绑定。Conflict 时保留编辑意图，重读、比对和显式解决，禁止把旧请求自动改成新版本。Unknown 会封锁发起视图，丢弃旧句柄并重开，通过消息 ID、草稿及版本检查原提交。Unavailable 涵盖保护缺失、数据不符及 Pending，停写并由可信宿主按独立证据处理。Missing 仅在完整、通过检查的整册中找不到目标时返回。独立锚点与密文同时丢失时，平台必须还能够证明该槽已配置，拒绝再次初始化。

## 复测证据

接口、绑定和用例固定提交 `6d8991e6627706b19ecbe181d4f4f166d59130f0`。代码中仅在实验特性或单测下提供会话模块。Rust 宿主的 Send 调用样例在实验特性文档测试中编译，主对话拆出子会话、原文授权与切页可参考同目录 tests.rs 中的 reopen 用例。

| 项目 | 本机隔离结果 |
| --- | --- |
| [重开、CAS、权限与故障](m03.txt) | 8 项定向通过。新建主对话、原话发至主对话、子对话引用、各自编辑、切换与重开、子对话发送并清空自己的草稿、主对话及另一子对话草稿不变。密文不包含合成原话或三份草稿的明文子串。单独语音会话跨页迟到、同片段 ID 内容冲突、重复输入、暂停拒绝、重开持久化。 |
| 互斥和权限 | 持锁期间另一个线程独立打开同一目录失败。两个编辑器同版提交仅首个成功，重复消息 ID 返回 Conflict。未解锁、旧登录、错误设备/用户/资源、读前或交付前失权、策略换代、撤写重授、task.read、转写越权、缺少原话来源权限均拒绝。 |
| 失败窗口 | 在申请 Pending 前丢失应答，重开检查原草稿。发布前失败时 Pending 阻断所有访问。新版本已经发布但回执丢失时，重开只见消息一次，原草稿已清，旧版本提交冲突。锁定恰好发生在 Pending 后时旧密文未变且槽继续阻断。锚点离线、缺失、版本回退、正文丢失、密文损坏和回放全部失败关闭。 |
| 构建 | [实验库](m03-build.txt)、[文档示例](m03-doc.txt)、[全特性离线检查](features.txt)、[make native](native.txt)、[make native-test](native-test.txt) 均通过。主回归为 87 单测、8 集成、4 编译拒绝。实验文档另跑共 5 项。另见 [独立角色](relay.txt)、[原宿主](outside.txt)、[无 Java 抽样](m03-summary.txt) 和 [重复回归](repeat.txt)。 |
| 失败记录 | 首次定向编译的 Store 返回值误用了模块内 Result 别名，补文档时一度把模块注释放在导入之后，均已修正。首次并行全量有 [一次隔离重开 WouldBlock](native-test-first-m03.txt)，目录描述符在并行进程测试中的短时继承是可能原因。测试仅对释放本轮句柄后的 WouldBlock 最多等待 40 × 5 毫秒，独立持锁对照仍立即拒绝。随后全量并行连续三轮通过，显式实验库并行单测亦通过。生产锁逻辑未修改。 |

身份、授权、时钟和独立锚点由进程内合成服务提供。当前测试重开保险库时保留独立锚点对象。未验系统登录、系统锁屏、Mac 安全密钥、可信首次配置、独立持久锚点跨断电、防止锚点与密文同时回滚、真实语音、Mac 原生桥、NSH 端上窗口及正式发布包。锚点 CAS 版本和会话认证证据的 checkpoint_version 属于两个域。若平台每次业务提交都换会话凭据，需要在变更边界重新绑定，不能在同一次提交过程更换凭据代次。

### 离线命令

依照 [独立目标与无 Java 白名单](../p08-phone-restart/README.md) 配置隔离 ROOT，使用原生稳定工具链绝对路径、离线锁文件和独立 tmp。在已有监测脚本的 commands 初始化之后加入以下阶段，再由 /opt/homebrew/bin/python3 "$ROOT/monitor.py" 依次传入 m03-build、m03、m03-doc、features、native、native-test、m03-repeat。进程采样可漏极短进程，环境与抽样分别核实。

```python
cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['m03']=[cargo_path,'test',*base,'--features','experimental-native-vault','vault::conversation::','--','--nocapture','--test-threads=1']
commands['m03-build']=[cargo_path,'build',*base,'--features','experimental-native-vault','--lib']
commands['m03-doc']=[cargo_path,'test',*base,'--features','experimental-native-vault','--doc']
commands['m03-repeat']=[cargo_path,'test',*base,'--features','experimental-native-vault','--lib']
```

实验变更只新建本轮随机临时目录、模拟用户、合成消息和独立内存锚点。测试正常退出及失败时均由夹具回收私有目录。原始索引和历史端侧未验状态见 [验收索引](../../PLUGIN_V09_ACCEPTANCE.md)。
