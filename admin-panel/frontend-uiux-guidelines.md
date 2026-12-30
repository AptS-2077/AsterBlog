# AsterBlog 管理端 UI 与交互约定

参考 [AsterDrive UI/UX](https://github.com/AsterCommunity/AsterDrive/blob/63e9d2cdc329939be1b777a26ffbb3a3ec9ef0ab/frontend-panel/frontend-uiux-guidelines.md) 和 [D9 样式变量](https://github.com/AsterCommunity/AsterDrive/blob/63e9d2cdc329939be1b777a26ffbb3a3ec9ef0ab/frontend-panel/src/index.css)。博客公开主题在根目录 theme 中独立维护。

## 视觉

- 采用 React、TypeScript、Vite、Tailwind CSS 4 和 Base UI。使用本地 Geist Variable 字体，中文回退系统字体。功能图标通过 Icon.ts 统一导出。
- 浅色为初始外观，可在个人设置切换深色或跟随系统。样式引用 style.css 定义的语义变量。深色沿用暖炭灰背景，确保正文、提示和选中状态可辨。
- 侧栏、页面和内容区用底色、留白和对齐关系分层。输入框、菜单和对话框保留边界。避免多层卡片和装饰性阴影。

## 交互

- 页面标题旁优先放一个主要操作。文章标题直接进入编辑器，低频操作放到该行的更多菜单。手机上也能直接找到入口。
- 未发布的文章可以保存草稿。已发布文章使用「修改并发布」。离开编辑器前确认放弃修改，发布失败时保留输入。
- 下架时需要填写原因。永久删除前显示文章标题并说明会删除修订和评论。破坏性按钮使用危险色和明确文字。
- 账号角色只影响界面入口，服务端独立鉴权。评论审核区才能显示评论 IP。
- 异步动作同时使用提交锁与按钮禁用。图标按钮使用可读名称，动效尊重减少动态效果设置。
- 关键改动检查 375、768、1024、1440 像素宽度，验证键盘焦点、长文本、空状态、取消和失败重试。
