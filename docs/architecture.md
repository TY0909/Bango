# 架构

Bango 是纯 Rust 的 NSH 桌面应用(Windows / macOS / Linux)。
这份文件说明分层、依赖方向,以及状态该放在哪里。

## 三层

NSH 本身分三层,应用只写最上面一层:

| 层 | 由谁提供 | 内容 |
|---|---|---|
| 原语 | `nsh-core` | 宿主元素、样式、布局、渲染、响应式、环境 |
| 行为组件 | `nsh_base` | 无外观的按钮、输入、菜单、弹层、导航、焦点、无障碍 |
| 风格组件 | **本仓库的 `ui`** | 应用的设计系统,唯一读取主题 token 的地方 |

功能代码只组合 `ui` 与 `nsh-core` 的布局原语(`view`、`text`、`scroll`、`List`),
不直接给 `nsh_base` 控件写样式。

## crate 与模块

```
crates/
├── core/        bango-core:纯 Rust,不依赖 NSH
│   ├── data/        内置蜜柑历史番剧底库快照 (`mikan_catalog.json`)
│   ├── model.rs     领域模型(番剧、字幕组、剧集、星期)
│   ├── season.rs    季度计算与数据源的季度命名
│   ├── catalog.rs   本地番剧索引(底库 + `catalog.delta` 合并与本地检索)
│   └── api/         蜜柑 (`mikanime.tv`) 端点 URL、DTO、HTML 解析与映射(纯函数,带测试)
└── app/         唯一依赖 nsh-* 的 crate
    ├── lib.rs       根组件 App、#[native_module]
    ├── main.rs      cargo run 的桌面入口
    ├── ui/          设计系统(见 docs/design.md)
    ├── shell/       窗口内容、顶栏、导航栈、AppState
    ├── components/  有领域语义的复用组件(如番剧卡片)
    ├── data/        用 NSH 的 fetch 执行 bango-core 的请求
    └── screens/     页面,一页一文件
```

依赖方向**只能向下**:

```
screens ──▶ shell ──▶ ui ──▶ nsh_base ──▶ nsh-core
   │           │
   └───────────┴─────▶ bango-core(纯领域)
```

`bango-core` 永远不依赖 NSH:它的测试用 `cargo test -p bango-core` 跑,
不需要显示器,也不链接 GTK。任何"能抽离 UI 的规则"都放这里
(季度计算、磁力链接解析、目录命名、排序、筛选)。

## 和旧分层的区别

旧项目按**技术**切 crate(`domain` / `source` / `storage` / `downloader` / `ui`),
带来三个问题:

1. `ui` 依赖不到领域类型,页面层被迫来回翻译;
2. `app/services/` 变成传输、状态、副作用的混合桶,读一个流程要跨四个 crate;
3. 每加一个功能都要同时改多个 crate,边界比功能还频繁变动。

新结构按**变化原因**切:

- `bango-core`:与界面无关的规则(谁都能测,不会被 UI 改动波及);
- `app/ui`:视觉语言(只随设计变);
- `app/screens`:一页一个文件(只随产品变);
- `app/shell`:装配与全局状态(只随导航/窗口变)。

页面是垂直切片:一个页面读 `AppState`、调用 `bango-core`、组合 `ui`,
不需要跨 crate 拼装。等某个能力真的需要独立(例如下载引擎要被别的进程用),
再拆 crate,而不是先按技术名词拆好。

## 持久化

- 用 NSH 的键值存储(`nsh_core::storage::Storage`):设备上是应用数据目录里的
  `storage.json`,Web 上是 `localStorage`,测试里换成 `MemoryStorage`。
  不手写文件、不自己拼路径。
- 设置不是页面:`AppState.settings_open` 控制一个居中对话框(顶栏齿轮打开),
  不进入导航栈;外观、下载目录、数据目录都在对话框里改。订阅卡片点击进入
  番剧详情,取消订阅是卡片上的独立小动作。
- 设置是**一个**键 `settings`(外观 + 下载目录),与订阅一样带版本号、
  读不懂时另存 `settings.broken`。
- 订阅是**一个**键 `subscriptions`,值是带版本号(`version: 4`,平滑兼容并升级
  `version: 3`)的 JSON 文档(`bango-core::subscriptions` 负责编解码,纯函数可单测),
  每条订阅记录已处理剧集集合(`handled_episodes`),读到不匹配版本或无法解析的
  文档时复制到 `subscriptions.broken` 再以空集运行,绝不静默覆盖。
- 首页当季列表与当前生效镜像域名分别缓存在 `home.cache`（6 小时 TTL + 跨季自动失效）与
  `catalog.origin` 中,读不懂时另存 `home.cache.broken` / `catalog.origin.broken`;
  冷启动首帧直接以本地缓存与已记忆域名渲染,跳过整页骨架屏等待并立即命中本地磁盘图片缓存。
- 本地番剧目录采用「内置历史底库 (`crates/core/data/mikan_catalog.json`) + `Storage` 增量层 (`catalog.delta`)」:
  首页当季刷新与跨季自动补齐只将与底库有差异的新增/更新条目写入 `catalog.delta`,
  读不懂时另存 `catalog.delta.broken`;若存储配额写满则降级为仅内存有效,不影响设置/订阅/下载历史。
- 写入失败(配额、设备拒绝)用 toast 说明;内存里的状态已经是新的,
  下一次成功写入会覆盖。

### Sheet 的样式归属

`nsh_base::sheet()` 元素自身的 `style`/`class` 作用在**模态根**上(整窗大小),
不是右侧面板;面板的宽度、背景与布局必须走 `popup_style`,遮罩走
`backdrop_style`。否则抽屉会变成整窗白底(我们踩过一次)。

抽屉还必须**常驻挂载**、由调用方用 `.open(..)` 控制开关:如果只在打开时放进
树里,关闭时元素立即消失,退出动画不会播。`ui::sheet()` 的 `.open(..)` 就是
为此而设。对话框的模态动画同理显式设为 `Fade`,不要用默认的 `Slide`。

## 搜索

- 搜索是**推入的页面**(`Route::Search`),`AppState` 只存 query;关掉页面即清空 query,
  不保留结果。结果页顶部复用共享二级页顶栏加搜索框,直接对本地 `CatalogIndex`(内置历史底库 +
  `catalog.delta` 增量层 + 当季实时条目)做多关键词与原名模糊检索(无在线搜索兜底),
  在结果较多时由用户点击「加载更多」按页展开本地结果。
- 番剧详情与字幕组剧集直接请求 `https://mikanime.tv/api/v1/bangumi/{id}` 与
  `/episodes`,按所选字幕组分页拉取并由 `bango-core::search` 按磁力哈希或标题+时间去重。
- 请求统一使用 `https://mikanime.tv` 并在映射层将返回里的 `mikanani.me` 链接改写为
  `mikanime.tv`,配合 `Cache-Control: no-cache`。

## 导航

- 作为唯一顶层页面的导航栈(`AppState.nav()` / `Nav`)按打开先后保存在 `routes` 中,
  由 `ui::nav_stack` 动态渲染:`on_dismiss` 按路由弹出,从搜索/已下载进入详情再返回时会回到原页面;详情页
  提供"返回上一页"和"回到主页"两个动作,其余二级页只有返回。窗口级弹层(设置、关于、下载抽屉)由
  `AppState.chrome()` / `Chrome` 持有。
- 顶栏只在首页出现;二级页隐藏顶栏,避免把顶层导航带进下钻流程。
- 页面的局部状态(详情页的字幕组筛选)由页面自己持有,离开页面即释放,
  不进 `AppState`。
- 设计系统页没有入口:开发构建用 `Cmd/Ctrl+Shift+D` 打开,演示状态由页面自己持有,
  release 构建完全隔离(`#[cfg(debug_assertions)]`)。
- 剪贴板写入是异步答案(0.9 的 `set_clipboard_text` → `Answer<ClipboardWrite>`):成功与失败分别
  用 toast 报告,不假设一定成功。

## 状态所有权

状态放在能保持它正确的最窄位置:

| 状态 | 归属 |
|---|---|
| 跨页面、跨窗口(订阅、设置、目录) | `shell::AppState` |
| 导航栈、搜索框与 Hero 过渡 | `shell::Nav` (`state.nav()`) |
| 窗口级浮层开关(设置、关于、下载抽屉) | `shell::Chrome` (`state.chrome()`) |
| 页面内的临时状态(展开、滚动位置) | 该页面的组件 |
| 可复用控件的行为状态(开关开合、弹层) | `nsh_base` 的元素 |
| 跨启动的数据 | 存储(`nsh.json` 的 `dataDir` 下) |

规则:

- **`AppState` 的 signal 私有**,只导出读与改的方法。页面不能 `.set()`;
- 受控值:调用方传入当前值,控件通过回调报告请求的变化,由归属者更新;
- 持久行为用 `#[component]`(拥有 signal / effect / 任务),纯展示片段用普通函数;
- 信号必须在**使用处**(绑定或闭包里)读取,不能在组件函数体里读一次就存成普通值;
- 复合修改放在一个 `batch` 里,让 effect 与 computed 看到一致的状态。

## 下载引擎

- librqbit 跑在**自己的线程 + 自己的 tokio runtime** 上,不与 NSH 引擎共享;
  界面不跨线程读它。
- 引擎把 `Snapshot`(任务列表 + 提示语 + 启动错误)发布在一个 `Mutex` 里,
  UI 仅在引擎已启动时开启 500ms 定时器轮询,变更时写入 signal(引擎未启动时零轮询),
  并在点击下载时先写入本地乐观 `Fetching` 状态;已完成记录的磁盘路径校验在后台
  `blocking` 线程完成并缓存,不在 UI 线程做同步 `stat`。这样引擎线程从不碰 NSH
  的 signal(`!Send`),也不需要 unsafe。
- 首次下载时懒启动,不下载就不绑定端口;`cancel` 对"还在取元信息"的任务
  也生效(取消集合,加完后立刻删除)。
- 目录:默认下载目录是 `~/Videos`;详情页的下载进入
  `<下载目录>/<番剧>-<字幕组>/<安全化标题>`,搜索页下载进入
  `<下载目录>/<安全化标题>`;会话与续传数据固定在 `<dataDir>/torrents`;
  磁力链接会补上内置 tracker 列表。
- 自动下载支持「全局偏好 + 单订阅覆写」(`Custom > Disabled > Inherit`):
  新订阅默认跟随全局设置里的总开关与语言/画质偏好(默认 `简体 · 1080p`);单个订阅可切为
  自定义包含/排除关键词或单独关闭。更新检查采用「远端匹配集 − (已处理集合 `handled_episodes` ∪ 本地文件 ∪ 下载历史/队列)」
  的集合差模型:新订阅或本地已有部分剧集时自动补齐未下剧集,默认跳过季末合集包,并按 `bango-core::release`
  解析出的集数去重择优(未标语言/画质的组不误杀);启动后、每 15 分钟、保存设置或新建自动订阅时触发检查。
- 关闭窗口隐藏到托盘,退出走托盘菜单或设置里的「退出」;`magnet:` 链接与
  `.torrent` 文件通过 `nsh.json` 声明并由 `next_url_scheme_open` /
  `next_open_files` 交给下载引擎。

## 开发与 `nsh run` 的一致性

`cargo run` 是平时最快的启动方式,但 NSH 只把主题、资源目录和 UI set 交给
`nsh run`/打包器,所以 `main.rs` 自己补齐同样三件事:

- `Root::tokens(theme_overrides(include_str!("theme.json")))`——与 `nsh.json`
  的 `"theme"` 同一份文件;
- `Root::app_id("app.bango.desktop")`——数据目录、存储与 `nsh run` 一致
  (缺少它时 `cargo run` 会落到 `…/default`);
- `set_ui_sets(vec![nsh_base::registry(), bango_app::registry()])`——组件
  注册表;图标不经过 assets,而是 `nsh-icon-lucide` 的 SVG 数据 URI(见
  `docs/design.md`)。

窗口尺寸、标题、单实例在 `nsh.json` 的 `"window"` 与顶层键里,`cargo run`
用 `main.rs` 的同名 `AppOptions` 值,两边保持一致。

## 调试界面

界面问题要在**没有其他窗口**的环境里看:独立 Xvfb 显示 + 截图,不受窗口管理器
与其它应用干扰。

```sh
Xvfb :99 -screen 0 1440x900x24 -nolisten tcp &
DISPLAY=:99 GDK_BACKEND=x11 cargo run &
DISPLAY=:99 import -window root /tmp/shot.png
```

## 数据层

- 端点 URL、线上 JSON/HTML 的形状(DTO)与映射都在 `bango-core/src/api/`(对接蜜柑计划
  `https://mikanime.tv`),全部是字符串进、领域类型出的纯函数,用固定 fixture 单测。
- `crates/core/data/mikan_catalog.json` 是冻结提交进仓库的历史底库快照,作为本地全量历史目录的唯一来源(不再维护离线抓取脚本);运行时由 `bango-core::catalog::CatalogIndex` 与 `Storage` 中的 `catalog.delta` 合并检索并增量追平新季度。
- `app/src/data/catalog.rs` 对外提供单一数据源客户端 `CatalogClient`(`state.catalog()`):负责执行请求、解析响应并把重定向域名探测与封面 URL 解析(`cover_url`)收口在数据层内部,页面层与状态层只消费 `Bangumi` / `Episode` 等领域模型。

### 数据源边界与为什么不提前抽 Trait

- 当前 `BangumiId`、`SubgroupId`、订阅文档与历史底库均以 Mikan ID 为主键;过去切换数据源的迁移成本主要来自不同站点 ID 体系映射与多来源剧集去重,而非 HTTP 传输差异。
- 在仍只有单一主数据源的阶段,提前引入 `dyn Trait` 只会增加异步装箱与无意义的模板代码;因此目前保持 `CatalogClient` 这一收口良好的具体接缝,等真正需要叠加第二数据源(例如作为特定番剧的剧集补充来源)时再按真实映射与合并需求演进为枚举或 trait。
- 页面用 `resource` 持有结果:加载中、错误、空、有数据四种状态都在
  界面里,错误有"重试"(`refetch`)。

## 异步与副作用

- 网络与磁盘用 NSH 的服务:`fetch`(原生 async)、`blocking`(线程上的同步调用)、
  `resource`(带加载状态、保留旧值、丢弃过期结果);
- 异步工作从事件、effect 或 resource 启动,**不作为组件函数体的无条件副作用**;
- 失败要显示在界面里(空态 / 错误态 / 重试),不能只写日志;
- 任务、定时器、按键绑定随其归属者结束。

## 测试

| 层 | 命令 | 内容 |
|---|---|---|
| 领域规则 | `cargo test -p bango-core` | 季度、解析、命名、排序、API 映射、订阅与设置编解码 |
| 界面与桩网络 | `cargo test -p app` | `tests/{flows,settings,subscriptions}.rs`:真实引擎与布局,`StubNetwork` 应答 |
| 真实网络 / 下载 | `cargo test -p app --test downloads -- --ignored` | 真实 session 与网络测试(默认跳过) |
| 真实平台 | `nsh test --target linux` | 焦点、键盘、滚动等平台行为 |
| 静态检查 | `nsh check` | Rust crate + TSX 测试的类型检查 |

界面测试选择器优先用语义(`role:button[保存]`、`label:搜索番剧`),
不用坐标;网络与时间用 `StubNetwork` 与手动时钟,不等待真实 IO。

## 清单文件

- `nsh.json`:应用元数据、`rust` crate 列表、根组件、主题、单实例。
  `version` 必须与 `Cargo.toml` 的 workspace 版本一致。
- `theme.json`:全部设计 token,是视觉的唯一来源。
- `crates/app/assets/`:随 crate 打进去的资源(SVG 图标、应用图标)。
