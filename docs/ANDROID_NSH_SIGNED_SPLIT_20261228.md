# Android 隔离签名分账页验证

Android 15 arm64 独立模拟器 `pawko_nsh_test`；测试宿主使用官方 NSH 0.11.1 AAR（SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`）和共享 Rust `2ce22d996ff18cba3c61e5b3b1cb0c40840c1153` 的 `page::dispatch`、ExclusiveHost，经 JNI。每批独立包标识、数据和测试信任库；只允许 `pawko.split.open`、`pawko.split.update`，其余声明须为空或 false，视图设置 `16,512,1000,100,1000` 限额。正式动态加载未开启。测试用户和参与人均为合成数据。

| 批次 | build 1 SHA-256 | build 2 SHA-256 | 公开测试根 SHA-256 |
| --- | --- | --- | --- |
| 原始手写页 | `4ba0e64c1625cc6c587ee264ac82b85705a0e8348ef826608f0a250e5ec5c358` | `9968b257f98b9bfe0ca8617cdeeca3fbde4aaed465ad432767fe818cfc4f8be5` | `abd0d42bb65009b35929f5fea98aca18c17725914005a6a74bd2f79dc625f16f` |
| 长拖候选 | `e0defa33fa04a6d97e1e6f404a58f71d69053e83f0891e3c4a924ddc3f15b49b` | `f807ec6f3316821f4401d5f0fbfffc1629b002696c1bdeb2ddd07ba709436627` | `7d8d6e8ef1ff64d30b5281789712a12c9c8c6938bc2d8bee8310ad2515813b93` |
| MiniCPM 现场生成结构 | `d94e4643c56a7775db7fc9f77aef183fe7294da413b58150249d488ee3c5e81b` | `18970b71a8cf1946dc7e84cce5e4f31bb31b767ff84029ed82ba032e53275841` | `b66495f5cc7276cde988f32a029d3cf181b73581eda6962737d4b37673eca2e8` |

三批均校验应用 ID `com.example.pawko.planexperiment`、1.0.0、build 1/2、最低运行时及能力上限，再由 NshTrust 验签导入原包并实际显示。现场批宿主固定参与人顺序 `alice,bob,charlie`，不从页面接收权威身份；前两批第三人是 `child`。金额以下为分，界面值核对总数 30000；连续拖动末值另核对 JNI 返回与界面相等。

| 批次 | 短拖权重 / 更新数 | 同起点长拖权重 / 更新数 | 顺序拖动三人后的权重和界面金额 | 升级及进程重开金额 |
| --- | --- | --- | --- | --- |
| 原始 | `[9,10,10]` / 1 | `[9,10,10]` / 1 | `[10,9,9]`；`[10714,9643,9643]` | `[10714,9643,9643]` |
| 长拖候选 | `[9,10,10]` / 1 | `[5,10,10]` / 3 | `[10,5,7]`；`[13636,6818,9546]` | `[13636,6818,9546]` |
| 现场生成结构 | `[9,10,10]` / 1 | `[5,10,10]` / 3 | `[10,5,7]`；`[13636,6818,9546]` | `[13636,6818,9546]`，权重也为 `[10,5,7]` |

现场批依次拖动后界面分别为 `[10000,10000,10000]`、`[12000,6000,12000]`、`[13636,6818,9546]`；对应三人图形宽度变化 147→245、245→147、294→233 像素。短拖为 `[9310,10345,10345]`，长拖为 `[6000,12000,12000]`；连续反向拖动后更新 6 次、末值 `[10,5,7]`，JNI 返回金额与页面一致。build 1 新身份显示 `[10000,10000,10000]`；另一新身份直接加载 build 2 显示 `[12000,12000,6000]`。升级及强制结束进程后重新加载实际保存的非默认值。三批均在持有更新请求时撤权并销毁视图，旧请求和新写请求被拒，重授重开后输入未变化；这是隔离测试宿主结论，不代表正式授权完整验收。

复测：准备独立 AVD、测试签名材料及对应批次原包和根，在仓库根执行 `NSH_SERIAL=emulator-5598 NSH_AAR=/path/to/official.aar SIGNED_DIR=/path/to/batch FIXTURE=field TEST_RUN=<新数字> sh tools/nsh-android-signed-service-test.sh`；其他批次用 `original` 或 `candidate`，每次须全新安装标识，不能清理或重置既有信任。脚本固定摘要、验证 AVD 路径，使用独立 target 和原生 rustup 且禁用包装器，依次导入、实际触控、切换身份、force-stop 后重开。原始结果路径分别为 `build/nshsignedservice-original-run2/{import,reopen}.txt`、`build/nshsignedservice-candidate-run2/{import,reopen}.txt`、`build/nshsignedservice-field-run2/{import,reopen}.txt`，构建目录为本地临时产物，不提交包、根或密钥。

现场附加 `field-run3` 在导入阶段中止，结果文件为空，不能计入通过；既有 run2 不受影响。现场模型在构建端生成结构，计算和宿主由手写及共享 Rust 实现，不是手机独立生成或构建。真实手机、正式身份与正式信任、相册独立断线重连仍未验证；Mac 双端成果另见相册记录。升级不是跨根升级，不能以此证明跨根或反回退恢复。
