# macOS 发行签名与 Apple 公证

《青墨行》（SwordMan）通过 GitHub Releases 分发 Apple Silicon 版。首次发布需要一张带私钥的 **Developer ID Application** 证书和 Apple 公证凭据。配置完成后，推送 `v0.6.0` 这类版本标签即可触发自动签名和公证。

## 1. 确认 Apple 会员和团队

登录 [Apple Developer 账户](https://developer.apple.com/account/)，在「会员资格详细信息」中确认 Apple Developer Program 会员资格有效，记下 [10 位 Team ID](https://developer.apple.com/help/glossary/team-id/)。手动创建 Developer ID 证书需要 Account Holder 权限。个人会员本人就是 Account Holder。

在 Mac 终端运行以下命令，检查当前钥匙串中可用的签名身份。

```sh
security find-identity -v -p codesigning
```

如果已有对应团队的 `Developer ID Application`，可跳到第 3 步。如果另一台 Mac 已生成证书及私钥，可在那台 Mac 直接导出 `.p12`。仅下载旧证书的 `.cer` 无法恢复原私钥。

## 2. 创建并安装签名证书

1. 在「聚焦」搜索「钥匙串访问」并打开。点击屏幕顶部「钥匙串访问」→「证书助理」→「从证书颁发机构请求证书」。
2. 填写 Apple 账户邮箱和常用名称，CA 邮箱留空。选「存储到磁盘」，将 `.certSigningRequest` 文件保存在项目目录之外。生成请求的这台 Mac 保留对应私钥。参见 [Apple 的 CSR 指南](https://developer.apple.com/help/account/certificates/create-a-certificate-signing-request/)。
3. 进入 [Certificates, Identifiers & Profiles](https://developer.apple.com/account/resources/certificates/list)，确认选中了上述 Team ID 所属团队，点「Certificates」旁的加号。选择 **Developer ID Application**。若出现中间证书选项，选 **G2 Sub-CA**。本项目的 DMG 和可执行程序共用这张证书，无需 Developer ID Installer。参见 [Apple 的证书说明](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)和 [G2 说明](https://developer.apple.com/help/account/certificates/replace-developer-id-certificates/)。
4. 上传刚生成的请求，继续并下载 `.cer`。在同一台 Mac 双击安装到「登录」钥匙串。
5. 打开「登录」→「我的证书」，展开该证书，确认下方有一把私钥。重跑第 1 步的命令，确认有效身份中出现 `Developer ID Application`，括号内的团队与 Team ID 一致。

### 钥匙串显示「证书不受信任」

先检查有效期和系统时间。若证书详情的「签发者名称」显示 `Developer ID Certification Authority` 且组织单位为 `G2`，检查钥匙串里是否有对应的中间证书。缺失时，在 [Apple PKI](https://www.apple.com/certificateauthority/) 的 **Apple Intermediate Certificates** 区域下载 **Developer ID - G2**，双击安装到「登录」钥匙串。保留系统默认信任设置，不要启用「始终信任」。参见 [Apple 的证书链排查说明](https://developer.apple.com/documentation/technotes/tn3161-inside-code-signing-certificates/)。

关闭证书详情再打开，并仅检查「登录」钥匙串。若同一张证书在多个钥匙串出现，导出「登录」中带配对私钥的那一项即可。

```sh
security find-identity -v -p codesigning "$HOME/Library/Keychains/login.keychain-db"
```

## 3. 准备两种密码

1. 在「我的证书」中选中这张证书，右键选择「导出」，选「个人信息交换 (.p12)」。将文件保存为主目录下的 `SwordMan.p12`。设置一个独立的强密码，存入密码管理器。若随后系统要求访问登录钥匙串，按 macOS 提示授权。导出格式里没有 `.p12` 时，检查该证书是否有配对私钥。
2. 在 [Apple 账户](https://account.apple.com/)开启双重认证，进入「登录和安全」→「App 专用密码」→「生成 App 专用密码」。名称可用 `SwordMan GitHub Actions`。记下生成的专用密码。Apple 账户主密码和双重认证验证码都不应填入 GitHub。参见 [Apple 专用密码指南](https://support.apple.com/zh-cn/102654)。

## 4. 一次性配置 GitHub Environment

在 [SwordMan 仓库的 Environments](https://github.com/Yangshifu1024/SwordMan/settings/environments) 打开 `macos-release`。部署规则为「Selected branches and tags」，仅一条 **Tag** 规则 `v*.*.*`。该环境允许版本标签自动发布，无需人工审批。只给可信的发布者推送此类标签的权限。扩充写入人员时，建议增加标签规则集或环境审批。参见 [GitHub 环境保护规则](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)。

在已登录仓库管理员账号的 Mac 终端，从仓库根目录执行以下命令。导出位置不同可替换最后一个参数。脚本固定写入 `Yangshifu1024/SwordMan` 的 `macos-release` 环境。它会检查环境规则、校验导出密码，通过 GitHub CLI 加密上传并覆盖同名 Secrets。证书和密码都无需粘贴到聊天、工单或代码里。

```sh
gh auth status
bash packaging/macos/configure.sh "$HOME/SwordMan.p12"
```

| 输入顺序 | 本机输入 | 对应的 Environment Secret |
| --- | --- | --- |
| 脚本自动读取 | 加密的 `.p12` 文件，自动转 Base64 | `MACOS_CERTIFICATE_P12_BASE64` |
| 1 | 刚才设置的导出密码 | `MACOS_CERTIFICATE_PASSWORD` |
| 2 | 开发者 Apple 账户邮箱 | `APPLE_ID` |
| 3 | 证书团队的 10 位 Team ID | `APPLE_TEAM_ID` |
| 4 | Apple 生成的 App 专用密码 | `APPLE_APP_SPECIFIC_PASSWORD` |

以下命令只列名称。确认五项齐全后，将加密的 `.p12` 和导出密码分开保管。勿提交私钥、证书或编码后的文件。Base64 仅是编码格式。

```sh
gh secret list --repo Yangshifu1024/SwordMan --env macos-release --json name --jq '.[].name'
```

## 5. 发布与验收

[Build SwordMan client](../../.github/workflows/client.yml) 的 `macos` 任务只申请一次 `macos-latest` 构建机。编译完成后，发布脚本直接使用本机的 `target/release/swordman`，无需上传和下载中间文件。

证书和 Apple 凭据仅在签名公证步骤注入。脚本在临时钥匙串中导入证书，只选择该团队的一张有效 Developer ID Application 证书，退出时清理钥匙串。编译与签名共享文件系统和进程环境，步骤级凭据限制不能提供独立机器的隔离。发布前应审核标签所指提交中的工作流、打包脚本和依赖变更。

DMG 内的 `SwordMan.app` 启用强化运行时和安全时间戳，镜像另行签名。脚本向 Apple 提交整个 DMG，在收到 `Accepted` 后装订并验证票据，再检查 Gatekeeper 评估结果。工作流只上传通过验证的 DMG 作为 macOS 发布附件。任何签名或公证失败，整个 Release 都会停止发布，保留已有草稿。

下载正式版后，在含 DMG 文件的目录执行以下验证。

```sh
image=SwordMan-v0.6.0-macos-arm64.dmg
hdiutil verify "$image"
codesign --verify --strict --verbose "$image"
xcrun stapler validate "$image"
spctl --assess --type open --context context:primary-signature -vv "$image"
```

打开 DMG，拖动应用到「应用程序」，推出映像，再从「应用程序」启动。确认游戏预热完成，可以进入存档。

## 排查与更新

| 现象 | 处理方法 |
| --- | --- |
| 找不到签名身份 | 确认选择 Developer ID Application、证书有效、私钥与证书配对、团队匹配。导出时只选一张证书。 |
| 公证认证失败 | 核对 Apple 账户、Team ID 和 App 专用密码。更改 Apple 账户主密码后，需重新生成 App 专用密码。 |
| Apple 拒绝或超时 | 在 Actions 的签名步骤查看 DMG 的提交 ID 及 Apple 问题列表。超时不会撤销 Apple 已收到的提交。 |
| 需要更新凭据 | 可重新运行配置脚本。若只更换 App 专用密码，运行 `gh secret set APPLE_APP_SPECIFIC_PASSWORD --repo Yangshifu1024/SwordMan --env macos-release`，在交互提示中输入。 |
| 修复凭据后重新构建 | 在 Actions 运行中选「Re-run failed jobs」。合并后的 macOS 任务会从编译开始重跑。重试旧标签仍沿用该标签原有的工作流。 |

参考 [GitHub 的 Apple 证书导入说明](https://docs.github.com/en/actions/how-tos/deploy/deploy-to-third-party-platforms/sign-xcode-applications)、[Apple 发行签名指南](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac/)、[磁盘映像打包指南](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution/)和[公证自动化指南](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow/)。
