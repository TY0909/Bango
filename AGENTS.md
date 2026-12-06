# Bango Agent Instructions

本文适用于整个仓库。改代码前先读:

- `docs/design.md` — 视觉语言、token、控件契约、评审清单
- `docs/architecture.md` — 分层、依赖方向、状态所有权、测试策略

上游规范(NSH 0.8):编码指南 <https://nsh.dev/zh-CN/docs/coding-guides>、
设计指南 <https://nsh.dev/zh-CN/docs/design-guides>、
项目结构 <https://nsh.dev/docs/project-structure>、
Rust 应用 <https://nsh.dev/docs/rust>。
签名以本地锁定的 0.8.1 源码为准,不要凭 React/CSS 经验类推。

## 结构

```
crates/core/        bango-core:纯 Rust,不依赖 NSH
crates/app/         NSH 应用(唯一依赖 nsh-* 的 crate)
  src/ui/           设计系统:唯一读主题 token 的地方
  src/shell/        AppState、顶栏、导航栈
  src/screens/      页面,一页一文件
```

- 依赖只能向下:`screens → shell → ui → nsh_base → nsh-core`,`bango-core` 无 UI 依赖。
- 业务规则(解析、命名、排序、季度、磁力)放 `bango-core`,放得进去就必须放。
- 页面是垂直切片,不要为单个页面新增通用抽象。
- `nsh.json` 的 `version` 与 workspace 版本同步;`nsh` 字段锁 `>=0.8`。

## UI 规则(硬性)

- 功能代码只组合 `ui` 里的控件,不直接给 `nsh_base` 控件写样式。
- 每个 `ui` 控件都包对应的 `nsh_base` 元素;按压、焦点、键盘、无障碍来自元素。
- 控件只接受 variant、size、状态、slot 和布局;不接受颜色、圆角、padding、字号。
- 颜色、圆角、尺寸、字体只从 `theme.json` 经 `ui/tokens.rs` 读取。
  页面里出现 `#hex`、`rgb()`、`oklch()`、`px(数字)` 视为 bug(布局刻度用 `.p_2()` 等)。
- 图标只用一套图标族(Lucide,经 `nsh-icon` + `nsh-icon-lucide` 提供);
  新增图标在 `ui/icon.rs` 的 `icons!` 清单里加一行(`IconName` → `Lucide::X`),
  不手画、不用字符或 emoji、不混图标族与线宽。
- 每个可交互控件要有 hover / active / focus-visible / disabled;焦点环用
  `ui::tokens::focus_ring`。
- 新控件先加到 `screens/gallery.rs`,浅色深色都看,再给功能用。
- 设计系统页没有导航入口:开发构建 `Cmd/Ctrl+Shift+D` 打开;不要把它加回
  tabs 或顶栏。

## 状态与响应式

- `AppState` 的 signal 私有,只导出读/改方法;页面不得 `.set()` 别人的状态。
- 持久状态用 `#[component]`,纯展示片段用普通函数。
- **signal 必须在绑定或闭包里读**;在组件函数体里读一次会永远显示第一次的值。
- 受控值:传入当前值 + 回调报告变化,由归属者更新;事件里用 `get_untracked()` 比较。
- 长列表用 `List` / `virtual_list`;每行状态按领域 id 存在数据里,不在行内建 signal。
- 异步走 `fetch` / `resource` / 事件,不在组件体里启动;失败要显示在界面上。

## 测试

- 领域规则:`cargo test -p bango-core`。
- 界面:`nsh test`(`App.test.tsx`,无头,按文本/角色/标签选目标,不用坐标)。
- 页面 + 桩网络:`cargo test -p app`(真实引擎与布局,`StubNetwork` 应答)。
- 平台相关行为:`nsh test --target linux|macos|windows`。
- 下载引擎:`cargo test -p app --test downloads -- --ignored`(真实 session,
  默认跳过)。
- 布局:不要在高为自动宽度的行里用 `flex_1` 撑文本列(会被压成 0 宽);
  详情页已改为单列 + Tabs。
- 真实网络测试默认 `#[ignore]`,需要网络时显式运行:
  `cargo test -p app --test home -- --ignored`,环境失败与源码失败分开报告。
- 修 bug 先加会失败的回归测试。

## 质量门禁

提交前全部通过:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- --deny warnings
cargo test --workspace
nsh check
nsh test
```

发版相关改动再跑 `nsh package --target <平台>`。
不要声称命令通过而没实际运行。

## 查看界面

在独立显示里运行并截图,不要依赖当前窗口管理器的布局:

```sh
Xvfb :99 -screen 0 1440x900x24 -nolisten tcp &
DISPLAY=:99 GDK_BACKEND=x11 nsh run     # 或 cargo run
DISPLAY=:99 import -window root /tmp/shot.png
```

`cargo run` 必须与 `nsh run` 同主题、同组件注册表(`main.rs` 已处理);
图标由 `nsh-icon` / `nsh-icon-lucide` 提供,不经过 assets 目录。

## 安全

- 不引入 `unsafe`(workspace lint 已禁止)。
- 不修改 `theme.json` 里的语义角色含义;缺角色先补 token。
- 持久化只用 NSH 的 `Storage`(键值),不手写路径;文档带版本号与纯函数编解码。
  读不懂的旧文档先另存(如 `subscriptions.broken`)再运行,绝不覆盖。
- 不改变用户可见的存储位置与文档格式而不加迁移与回归测试。
- 保留 `crates/app/assets/icon.png`(打包图标)与 README 截图的一致性。

## Git

- 不创建分支、不提交,除非被明确要求。
- 不回滚与本任务无关的改动。
