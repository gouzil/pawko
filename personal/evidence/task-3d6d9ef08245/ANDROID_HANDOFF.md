> Historical handoff only: Java/JNI integration is retired. Use the shared Rust API directly through a non-Java native host; this file is evidence, not a current integration instruction.

# Android 0.11.1 对接及独立验收

此页为隔离测试交接，不能用于开放正式动态加载。样本、测试根与 SHA-256 见 `docs/NSH_V08_EVIDENCE.md` 本轮记录；应用 `com.example.pawko.planexperiment`，仅声明 `pawko.split.open` 和 `pawko.split.update`。公开根只能验证本次临时测试证书，不能作为生产信任根。

1. 由宿主独立验签、核对应用、build、精确能力和当前信任状态，并真实配置每个视图的权限及资源上限；任一步不确定都拒绝加载。
2. 官方 0.11.1 `NshView.handle(String, NshView.HostHandler)` 对应两个名字逐一注册；`HostHandler.handle(Object data, NshHostReply reply)` 在 UI 线程收到 Java JSON 对象，`reply.resolve(Object)` 或 `reply.reject(String)` 可从其他线程回答一次。对 `reply.isPost()` 不执行副作用；不要注册其它方法。未经确认不能假定示例已在 Android 生产接口接通。
3. 把调用送入与身份切换、撤权、视图关闭共用的串行宿主执行器，在执行前核对受保护用户、设备、视图和会话代际以及已批准的 app、版本和资源；JSON 先限长、限层数和类型，不能由页面决定这些信任值。在提交前与撤权串行复核，失效就拒绝，未核实的在途结果不能回报成功。
4. 已完成身份验证和明确授权的测试宿主取得 `ExclusiveHost`、显式 `recover` 并重新发放 read/write/calc 票据，将同一 owner 保持在串行执行器内。JNI 包装应调用 `page::dispatch(&mut host, method, &read, &write, &calc, app, title, source, &expected_ids, &request)`；后四项由可信宿主绑定，`request` 仅含整数分 `total`、宿主认可的 `ids` 和整数 `weights`，返回 JSON `inputs`、`amounts`。该签名是 Rust API，JNI 传参及生命周期仍由 Android 实现，当前并无可直接调用的 JNI ABI。
5. 成功后才 `resolve`；任何 `Err`、存储不确定或锁丢失就 `reject` 并关闭或停止该视图，停止相关副作用。不得从失败回执推断已经撤权成功；复核身份及受保护状态、显式恢复并重新授权后方可接受新请求，旧票据不得复用。

建议在专用模拟器使用可检查的合成安装及本轮包：先确认初始页面三人 100 元，分别拖动三个滑块并从实际回调核对各自输入变化、Rust 每次结果守恒及各图宽随金额变化；另将权重调整为非默认值，记录返回与实际落盘，升级 build 2、完整进程重启并核对同一用户数据未重置。对一个无效新包、撤销后旧视图再次拖动、复授权后旧票据、其它用户和重入并发分别记录错误、文件变更与零额外写入，并核对正常新授权仍可更新。回调实际到 Rust、包实际加载、资源限制及设备系统授权须分开留证；无法证明时保留旧可信版本和数据。
