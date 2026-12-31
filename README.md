# AsterBlog

自托管的多人博客首版。公开文章由 MiniJinja 预生成，关闭 JavaScript 仍可阅读。创作中心使用 React、TypeScript 和 Vite，随 Rust 服务一起打包。Axum 负责 HTTP 接口，AsterForge 提供密码保护和数据库连接工具。

## 本地运行

需要稳定版 Rust 1.95 或更新版本、Bun 1.x、Node.js 22.12+ 和本机编译工具。Linux 构建建议准备 C/C++ 工具链、CMake、Perl 和 pkg-config。前端资源需要先生成。

```sh
cd admin-panel
bun install --frozen-lockfile
bun run build
cd ..
cargo run --locked
```

1. 用浏览器访问 [本机站点](http://127.0.0.1:3100/)。全新站点会转到 `/setup`。在服务终端找到 32 位一次性安装码，粘贴到验证页面。不要将安装码或启动日志发给别人。
2. 选择 SQLite，或填入已有空 MySQL 8.4 / PostgreSQL 17 数据库信息。测试通过后继续。使用环境变量预设连接时跳过手工填写。
3. 填写站点标题、管理员用户名、密码和可选的 Gravatar 头像邮箱。账号使用 3 到 32 位小写英文字母、数字、横线或下划线，密码至少 12 个字符。公开注册默认开启，可在此处关闭。
4. 完成后访问 [创作中心](http://127.0.0.1:3100/admin/)。首篇「你好，世界！」已公开，可以直接修改或删除。

安装码从启动起 30 分钟内有效。验证成功即作废，临时安装凭证仅保存在当前页面内存中，沿用原到期时间。若刷新或离开未完成的向导，请重启服务领取新码。安装后 `/setup` 和 `/api/setup` 均返回 404。站点配置和首个管理员一起提交。连接错误、已有安装标记但站点缺失、数据库表不完整时停止启动，请检查配置与备份，避免对原库重复初始化。

## 写作和管理

- 登录用户名唯一且不可更改。「个人设置 → 公开昵称」可设置 1–64 个字符，允许重名。默认昵称与用户名相同，未修改时读者会看到相同的文字。
- 修改昵称会同步更新站内文章署名和历史登录评论。未登录评论保留提交时的昵称。管理员可在「用户管理」中通过 @用户名 区分同名账号。
- 访客可评论。管理员在「用户管理」中分配作者权限、停用账号和开关注册。角色变化会退出该用户的全部会话。
- 作者管理自己的文章，管理员管理全站。文章无需送审。草稿可以保存和预览，公开文章使用「修改并发布」。修订可以载入编辑器，再决定是否提交。
- 作者和管理员都只能将自己的文章撤回为草稿。管理员可以填写原因下架他人的文章，只有管理员可以解除下架。回收站永不自动清空。作者可以永久删除自己的回收站文章，管理员可永久删除全部。永久删除会同步移除修订和评论。
- 未登录评论先审核，已登录评论直接显示。昵称和正文必填，未登录时可选填邮箱与个人网站。每条评论的 IP 仅显示在所属作者和管理员的审核区。邮箱只用于生成头像标识，AB 代取 Gravatar，加载失败显示本地默认头像。
- [账号、文章与评论生命周期](docs/lifecycle.md) · [管理端设计约定](admin-panel/frontend-uiux-guidelines.md)

## 部署与数据

从数据库版本 1 升级时，先停止旧服务并备份数据库和 data 目录。单独启动新版服务一次，系统自动迁移账号及关联数据。请勿同时运行新旧版本。升级后如需回退，须恢复旧版备份。详见[数据库迁移](migration/README.md)。

打包使用 `cargo build --locked --release`，将 `target/release/aster_blog` 放在持久目录中运行。固定工作目录，备份相对路径 `data/` 和所用数据库。SQLite 使用 WAL，在线备份请使用 SQLite 备份工具，或停机后复制整个目录。配置文件可能含数据库凭据，禁止公开服务此目录。

| 环境变量 | 行为 |
| --- | --- |
| AB_BIND | 默认 127.0.0.1:3100。公网部署建议使用 HTTPS 反向代理 |
| AB_DATABASE_URL | 首次运行时可设置完整数据库 URL。连接配置标记写入 data/connection，使用此方式安装后每次启动都要提供同一变量。通过向导填写的连接则保存在该文件中，Unix 下权限为 0600 |
| AB_SECURE_COOKIE | 1 仅通过 HTTPS 传递会话。直接监听非回环地址时默认开启。通过回环地址反代 HTTPS 也应明确设置为 1 |
| AB_TRUSTED_PROXY | 一个精确的代理 IP。仅该代理可通过 X-Real-IP 传递真实地址。代理必须覆盖客户端发来的同名头。未配置时取 TCP 对端地址 |

首版为**单实例**，同一数据库只运行一个 AB 服务。写入串行化，发布时全站生成，新页面准备好后一次切换，启动时由数据库重建。公开页面保留在进程内存中，站点规模增长会增加内存和重建时间。登录与注册共享每个来源地址每分钟 20 次的进程内限制，评论另计。启用公网访问前请使用 HTTPS，限制安装期间的访问，检查代理配置与日志权限。会话有效期为 12 小时。

### 导出静态站

```sh
target/release/aster_blog export public-v1
```

使用新的输出目录。产物只含公开内容、样式和评论脚本。独立托管请部署到域名根路径。互动评论及创作中心需要同源的 `/api/` 和 `/admin/`。发布、撤回和下架变更不会自动同步到导出目录或 CDN。部署者需重新导出、切换整站并清除旧副本及缓存，避免已撤回内容继续公开。

## 测试

先按上文构建前端。集成测试需要 Python 3 和本机回环端口，外部数据库矩阵还需要 Docker 和 Bash。浏览器测试默认使用 Playwright Chromium，可通过 CHROMIUM_BIN 指定已安装的 Chromium。

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
ASTER_TEST_DATABASE_BACKEND=postgres cargo test --locked --test lifecycle
ASTER_TEST_DATABASE_BACKEND=mysql cargo test --locked --test lifecycle
cd admin-panel
bun run check
bun run test:coverage
bunx playwright install chromium
bun run test:e2e
```

脚本会在临时目录安装、写入和删除测试文章，使用独立测试数据库。不要将 tests/lifecycle.py 的 AB_TEST_DATABASE_URL 指向已有站点。
