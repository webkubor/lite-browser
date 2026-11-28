# Outlook.com 接入与自发自收

1. 在 [微软注册页](https://signup.live.com/) 申请目标 Outlook.com 地址。用户名以微软页面的可用性为准。账号持有人核对许可、真实资料和恢复方式。密码和恢复码保存到个人凭据库。登录 Outlook 网页版并打开收件箱，确认邮箱已开通。
2. 在 Microsoft Entra 的“应用注册”中建立自有应用，选择支持个人 Microsoft 账号的账户类型。在“身份验证”启用公共客户端流。为 Microsoft Graph 配置委托权限 Mail.Read 和 Mail.Send。记录“应用程序(客户端) ID”。
3. 将客户端 ID 注入 OUTLOOK_CLIENT_ID。生成一次 32 字节随机密钥（64 个十六进制字符），经凭据库注入 OUTLOOK_CACHE_KEY。首次授权命令和服务须使用相同的两个变量和 LITE_BROWSER_HOME。缓存密钥随部署保管；更换或遗失后须重新授权。Docker Compose 使用同一个数据卷和环境文件。
4. 从项目根目录运行以下命令，将地址替换为实际邮箱。仅由账号持有人在此次命令显示的微软页面输入设备代码并同意读信、发信。登录完成后本地保存加密缓存。服务运行时自动续期；同意被撤销或微软要求重新登录时重做此步。

   ```sh
   node src/outlook-worker.mjs login <邮箱地址>
   # Compose 部署使用容器内相同的命令
   docker compose exec app node src/outlook-worker.mjs login <邮箱地址>
   ```

5. 在控制台的“真实邮箱账号”连接该邮箱，或调用 MCP 工具 email_account_add，参数为 address 和 label。保存返回的 id。这里会实际访问收件箱并核对授权账号。
6. 用 email_account_send 传 account_id、to、subject、text。验收时收件人填该邮箱自己，主题用本次独有的随机标记。微软接受请求后，每隔几秒调用 email_account_messages，按相同账号和完整主题匹配收件结果。仅在读回相同邮件时记录收发通过。未读回时先检查收件箱和垃圾邮件，避免重复发送。
7. 停用时在微软账号的应用授权管理中撤销权限，再清理对应账号的本地授权缓存。SOP 和验收记录只保存步骤、时间与结果。

[微软设备授权流程](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code) · [Graph 发信接口](https://learn.microsoft.com/en-us/graph/api/user-sendmail)
