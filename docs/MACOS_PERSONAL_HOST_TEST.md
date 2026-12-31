# Mac 受控页面与共享 Rust 分账接口

此项使用手写、随测试宿主构建的 NSH 页面，不运行或重编任何签名原包。测试页面使用 `pawko.split.open`、`pawko.split.update` 调用，另有仅测试的 defaults/report 探针；Rust 宿主把请求交给 `1190124d5dda6a93bd1f563bd46f8e6cf3e1b160` 原样导出的 `personal/shared/src/page.rs::handle` 和同版 `Service`、`policy.rs`、`split.rs`。测试专用 host 固定合成身份、成员、任务和授权，页面无法提供这些权限参数。所有调用、撤权、身份切换及关闭在同一进程同一个互斥边界串行，测试同时只允许一个视图；这不证明跨进程锁、操作系统授权或正式身份认证。

打包隔离原生宿主中，实际 AppView 挂载并通过其无障碍按钮触发 Rust 更新：300 元默认 100/100/100；更新权重 5/5/7 后返回 88.24/88.23/123.53 并保存。关闭视图及服务、以新默认 120/120/60 重开，仍返回保存的 5/5/7；撤权后以旧票据再次触发页面回调被拒绝，重新打开并切换测试身份后再次触发旧票据也被拒绝；未覆盖已经完成计算但尚未送达的并发回调。另一测试身份看到自己的 120/120/60 默认、保存 100/100/100 并重开后保持；第一身份仍保有 5/5/7。退出第一个原生宿主进程后，第二个独立进程打开相同合成数据库仍恢复 5/5/7。全部使用新的临时数据库、临时 AppView 数据目录、关闭磁盘缓存和模型，未开启配对监听。

复现需要官方 NSH 0.11.1、隔离 Cargo 缓存、SQLite 系统库和本仓库中可读的上述本地对象；不合并对方分支。下述导出目标必须不存在，构建脚本逐文件校验固定 SHA-256。首次准备依赖时 `cargo fetch` 仅下载锁定的 Rust 依赖，不运行模型生成内容。

```sh
sh tools/export-personal-test-source.sh /absolute/path/to/new-isolated-snapshot
export PAWKO_PERSONAL_SOURCE=/absolute/path/to/new-isolated-snapshot/personal
# 先设置 NSH_SOURCE、NSH_BIN、独立 CARGO_HOME / CARGO_TARGET_DIR，
# 按 MACOS_NSH_V08_ACCEPTANCE.md 禁用本进程共享包装器。
"$HOME/.cargo/bin/cargo" fetch --locked --manifest-path "$PAWKO_PERSONAL_SOURCE/shared/Cargo.toml"
sh tools/test-nsh-personal-mac.sh
```

此页面和合成输入不是原包的生成页面，结果不能算作原包加载、生成页面接入、真实系统权限、设备联测或正式动态激活。正式包不包含此测试桥；动态包仍关闭。`1190124` 尚无跨进程权限锁和受保护安装/信任记录，不能用于实际个人数据。M01–M06 和原包预检的其他局限见 `MACOS_NSH_V08_ACCEPTANCE.md`。
