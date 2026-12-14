# 设计标准

这份文件是 Bango 的视觉与交互规范。功能代码只能组合 `crates/app/src/ui/`
里的控件;缺什么先补 `ui`,不要在页面里就地发挥。

来源:NSH《设计指南》与《编码指南》。偏离需要在这里写明理由。

## 目标平台

只做桌面:**Windows、macOS、Linux**。三者共用一套交互与密度。

- 指针 + 键盘优先:hover 存在、焦点可见、常用命令有快捷键、纯图标控件有 tooltip。
- 紧凑控件:高度 28 / 32 pt,图标 14 / 16 pt,行高 28–36 pt。
- 常驻导航;浮层锚定在触发器上;对话框在窗口内居中;Escape 关闭。
- 不做移动端与 TUI 变体。

## 视觉语言

安静的桌面工具:暖中性底色 + 一个克制的陶土色强调色。层级由**间距、边框与
字重**表达,不靠颜色堆叠;强调色只出现在主操作、选中态与焦点环上。

配色参考:Apple HIG 的语义色与对比度要求(正文/背景 ≥ 7:1,次要文字 ≥ 4.5:1),
色相取自 Claude 客户端的"纸与陶土"暖中性系:

| 角色 | 浅色 | 深色 |
|---|---|---|
| `background` 纸面 | `#faf9f5` | `#1c1b1a` |
| `card` / `popover` | `#ffffff` | `#242321` / `#2a2926` |
| `foreground` 正文 | `#1f1e1c` | `#f5f2ea` |
| `muted-foreground` 次要文字 | `#6e6a62` | `#a8a29a` |
| `primary` 主操作 | `#b55432` | `#d97757` |
| `tab-active` 选中页签 | `#ffffff` | `#423e39` |
| `border` / `input` | `#e4e0d6` / `#d9d5ca` | `#3a3733` / `#443f3a` |
| `ring` 焦点环 | `#b55432` | `#d97757` |
| `scrim` 对话框/抽屉遮罩 | `rgb(0 0 0 / 20%)` | `rgb(0 0 0 / 55%)` |
| `destructive` | `#b23a2f` | `#e5715f` |

规则:

- 强调色是**稀缺资源**:主按钮、选中 tab、焦点环、链接;其他一律中性。
- 不用纯黑纯白做大面积(浅色纸面偏暖,深色是暖炭灰,不是 `#000`)。
- 卡片靠 1px 边框与 1–2 级表面色差分层,不用阴影堆叠。
- 中文正文与标题的字重差用 400/600,不用 700+。

## 主题 token

唯一来源是根目录的 `theme.json`(shadcn `cssVars` 格式,`nsh.json` 的 `"theme"`),
`nsh run` / `nsh package` / `cargo run` 读的是同一份。页面与控件**不得**出现
`#hex`、`rgb()`、`oklch()` 字面量,也不得直接写 `px(...)` 几何——除了
`ui/tokens.rs` 里由 token 读出的值。

### 颜色角色

| Token | 用途 |
|---|---|
| `background` / `foreground` | 应用底色与其上的正文 |
| `card` / `card-foreground` | 卡片与分组表面 |
| `popover` / `popover-foreground` | 菜单、浮层、tooltip |
| `primary` / `primary-foreground` | 主操作与其上的文字 |
| `secondary` / `secondary-foreground` | 次要操作 |
| `muted` / `muted-foreground` | 安静表面;说明、占位、次要文字 |
| `accent` / `accent-foreground` | hover / 高亮的行与项 |
| `destructive` / `destructive-foreground` | 破坏性操作与错误 |
| `success` | 完成、可用(应用扩展 token) |
| `border` / `input` / `ring` | 分隔线、输入框边框、焦点环 |

`destructive-foreground`、`success` 是应用在 shadcn 之外的扩展 token,
Rust 里用 `theme().color("success")` 或 `ui/tokens.rs` 的封装读取。

### 几何与字型

| Token | 值 | 用途 |
|---|---|---|
| `radius` | 10 px | 控件圆角 |
| `radius-card` | 12 px | 卡片 |
| `radius-badge` | 6 px | 徽标 |
| `pad-card` | 16 px | 卡片内边距 |
| `btn-pad-sm` / `btn-pad-md` | 10 / 14 px | 按钮水平内边距 |
| `control-sm` / `control-md` | 28 / 32 px | 控件高度 |
| `badge-height` | 20 px | 徽标高度 |
| `topbar-min` | 48 px | 顶栏最小高度 |
| `progress-height` | 6 px | 进度条 |
| `card-width` / `cover-height` | 160 / 220 px | 卡片最小宽度与封面比例 |
| `card-title-line-height` / `card-title-height` | 20 / 40 px | 卡片两行固定标题槽 |
| `grid-max` | 1440 px | 内容列最大宽度 |
| `switch-*` | 34 / 19 / 15 / 2 px | 开关轨道、滑块、内缩 |
| `icon-sm` / `icon-md` | 14 / 16 px | 图标尺寸 |
| `ring-width` / `ring-offset` | 2 / 2 px | 焦点环 |
| `motion-fast` / `motion-base` | 100 / 160 ms | 交互微过渡与浮层/封面淡入时长 |
| `font-sans` / `font-mono` | 系统字体栈 | 全局正文与等宽 |

间距与字号用 Tailwind 刻度(`.p_2()`, `.gap_3()`, `.text_sm()`, `.text_xs()`),
不写任意点值。文本容器给最小高度与内边距,不写固定高度——用户的字号缩放
会让文字变高,容器必须跟着长。

## 交互状态

每个可交互控件都必须有,并且由 `ui` 统一实现:

- **hover**:背景换成 `accent`,或整体 `opacity(0.9)`(实心按钮)
- **active**:`opacity(0.75)`
- **focus-visible**:`ui::tokens::focus_ring`(`ring` 色描边)—键盘可见,点击不显示
- **disabled**:`opacity(0.45)`,不再响应按压
- **selected**:由 `nsh_base` 元素上报给读屏,外观由控件负责

按钮、开关、输入框等**一律包 `nsh_base` 的同名元素**:按压、焦点、键盘、
无障碍来自元素;`ui` 只加外观。不要用可按压的 `view()` 重做控件。

## 图标

规范来源:NSH《设计指南》要求 `ui` 层有**一个 `Icon` 组件 + 一套图标族**
(默认 Lucide),以 `.svg` 资源导入、颜色来自 token;整套只用**一个线宽**,
尺寸取自刻度,不允许字符或 emoji 当图标。

我们的做法(与生态一致):

- 图标库:社区标准 `nsh-icon` **0.2.4** + `nsh-icon-lucide` **0.2.4**
  (huacnlee;Apache-2.0;图标为 Lucide ISC)。每个图标是编译期常量
  (`data:image/svg+xml` + `currentColor`),只有代码点名的图标进二进制;
  `nsh run`/TSX 场景同样可用(`nsh add nsh-icon-lucide`)。
- 组件:`ui::icon(IconName).size(IconSize).tone(IconTone)`,枚举与映射在
  `ui/icon.rs`;绘制走 `nsh_icon::icon(...)` + `.text_color(...)`,
  颜色由 `currentColor` 继承。新增图标 = 在 `icons!` 里加一行
  (`IconName` → `Lucide::X`),**不要手画、不要混图标族**。
- 尺寸:`icon-sm` 14pt / `icon-md` 16pt;线宽用 Lucide 的 2(24×24 网格)。
- 图标只用于补充标签;纯图标按钮必须有 `accessibility_label` 和 tooltip。

## 控件清单

已实现(在 `ui/`):

| 控件 | API | 说明 |
|---|---|---|
| Button | `ui::button(label).variant(..).size(..).leading_icon(..).disabled(..).selected(..).on_press(..)` | primary / secondary / outline / ghost / danger × sm / md |
| IconButton | `ui::icon_button(icon, "读屏名称")` | 必须有 `accessibility_label` |
| Icon | `ui::icon(name).size(..).tone(..)` | foreground / muted / on-primary / danger |
| Text | `ui::text(content).size(..).tone(..).weight(..)` | 语义字号、字重与颜色角色(`Xs`/`Sm`/`Base`/`Xl`/`Prose`/`CardTitle`),支持动态 `tone_live` |
| Poster & Grid | `ui::poster(size)`, `ui::card_title(title)`, `ui::poster_grid()`, `ui::tile_grid()` | 卡片/详情封面框、无封面占位、角标、骨架与自适应流体网格 |
| InteractiveCard | `ui::interactive_card(label)`, `ui::hover_card()` | 基于 `nsh_base::button` 的可按压卡片与复合卡片容器 |
| Nav | `ui::nav_stack(home, pushed)`, `ui::nav_page(key, title, content)` | 导航栈与无系统顶栏页面容器 |
| Surface & Layout | `ui::window_surface(..)`, `ui::toolbar()`, `ui::page_container()`, `ui::growing_column()`, `ui::prose(..)`, `ui::divided_row()`, `ui::status_dot()` | 窗口底色、工具栏、最大宽度页容器与分隔行 |
| Input | `ui::input(value, placeholder, on_change)` | 受控值;placeholder 兼作读屏名称 |
| Field | `ui::field(label).description(..).error(..).control(..)` | 标签 + 控件 + 说明/错误 |
| Badge | `ui::badge(label, tone)` | neutral / outline / danger,保持稀缺 |
| Card | `ui::card().child(..).gap(..)` | 分组表面 |
| Separator | `ui::separator()` | 1 px 分隔线 |
| Switch | `ui::switch(checked, label, on_change)` | 受控值 |
| Checkbox | `ui::checkbox(checked, label, on_change)` | 受控值 |
| Select | `ui::select(options, value, placeholder, on_change)` | 包 `Select`;触发器是应用的样式 |
| Tabs | `ui::tabs(items, active, on_select)` | 包 `Tabs` / `Tab`,选中项同时上报读屏 |
| Tooltip | `ui::tooltip(text)` | 传给元素的 `.tooltip(..)`;`IconButton::tooltip` 已封装 |
| Popover | `ui::popover(trigger, content)` | 包 `Popover`,元素自己开关 |
| Menu | `ui::menu(trigger).item(..).destructive_item(..).disabled_item(..).separator()` | 包 `Menu` / `MenuItem` / `MenuSeparator` |
| Dialog | `ui::dialog(title).description(..).content(..).footer(..).on_cancel(..)` | 包 `dialog()`(模态层、Escape、焦点) |
| Sheet | `ui::sheet(title).content(..).footer(..).on_close(..)` | 包 `Sheet`,右侧抽屉 |
| Toast | `ui::toasts()` → `show(..)` 与 `host()` | 包 `toast_stack` / `ToastManager` |
| Avatar | `ui::avatar(name)`, `ui::avatar_icon()` | 首字圆牌 |
| Skeleton | `ui::skeleton()`, `ui::skeleton_lines(n)` | 静态块,不做闪烁 |
| ListItem | `ui::list_item(title).subtitle(..).leading(..).trailing(..).selected(..).on_press(..)` | 建在 `Button` 上,是键盘焦点停靠点 |
| Empty / Loading | `ui::empty_state(..)`, `ui::loading_state(..)` | 列表的两种状态 |

待建:

- `ContextMenu`(右键菜单):第一个用到右键的页面再加;
- `TextField`(多行):NSH 的多行文本是 `TextView`(富文本编辑器),不是表单 textarea;
  等确实需要多行输入(例如备注)时再包;
- `VirtualList` 行控件:等接上真实下载/订阅列表时再定行高与 key。

## 顶栏

不出现应用名(窗口标题已经说明);左边是「我的订阅」,中间是搜索框,右边是
下载中心与设置的图标按钮(**齿轮** = Lucide `settings`)。设置不是页面,而是一个
**居中的对话框**(中等表单,480pt;Escape / 背景点击 / 居中的"关闭"按钮关闭),
因为它不常用,不该占一个常驻位置。对话框与抽屉的遮罩用 `scrim` token(浅色黑
20%、深色黑 55%),不用背景色冲淡内容。

## 页面

- **新番(首页)**:本季作品的流体卡片墙,没有页面标题。内容列最宽 `grid-max`
  (1440)且在宽窗口中居中,CSS Grid 按最小宽度 `card-width` (160)自动填满列数;
  横向间距 20、纵向 24。卡片 `components::bangumi_card`:封面(按 160:220 比例缩放,
  无封面时用安静占位)、标题(最多两行)、一行次要信息(按上下文省略剧场版与重复星期,
  保留更新日期)。卡片本身是 `Button`,可 Tab 到达。加载中显示同尺寸骨架卡片,
  失败时显示原因与"重试",空季或空筛选显示对应空态。

- **详情**:顶部只有返回/回主页,不显示页面标题;封面(200×280)与右侧徽标 + 简介
  (硬换行折叠成一段,行高 21pt,正文测宽 720pt);字幕组 Tabs 在边框外,
  没有"全部字幕组",默认选第一个、可切换其他组;边框内顶部是当前组名 + 订阅按钮,
  下面是剧集行。剧集行是 `ListItem`:标题、`大小 · 发布日期`,尾部是
  "复制磁力链接"、"暂停/继续"和"下载"图标按钮(有 tooltip)。加载中骨架、
  失败重试、空态。
- **已下载(二级页)**:从订阅卡片主体进入,只保留返回;列出订阅目录下的发布
  文件夹,顶部可打开文件夹;空态说明从详情页下载后出现。没有页面标题。
- **下载中心**(右侧 440pt 抽屉):面板用 `card` 表面(与页面区分)+ 左侧 1px
  分隔线 + 阴影,否则浅色下白面板在浅色页面上滑入时"看不见面板,只见内容闪现";
  标题栏带关闭 ×,内容可滚动。抽屉只在打开或退场期间存在于组件树里,
  退场动画结束(`SheetEvent::Close`)后由 `AppState::finish_sheet_close` 移除,
  避免窗口全屏/缩放时留下不可见的旧面板帧。每个任务一行
  ——标题、状态徽标、进度条、`百分比 · 已下载/总量`、速率,进行中可取消;
  引擎启动失败或没有任务时有对应状态。进行中的任务可暂停/继续,暂停中的也可取消。

- **搜索**:结果页顶部是返回 + 与首页相同的搜索框,没有页面标题;发现番剧时先按
  顺序用标题卡片占位再渐进补全封面与详情(避免布局位移);资源放进带边框的 `card`,
  本地每页 50 条即时分页(上一页/第 N 页/下一页),第 2 页起失败时保留已载入条目
  并提示部分失败与重试;关页清空搜索框。加载骨架、无结果空态、失败重试。

- **我的订阅**(二级页):固定头部只有"返回",没有页面标题。卡片与首页同一套
  海报(160×220 封面、标题、字幕组);点卡片主体进入该订阅的已下载剧集页,
  下面三个操作:查看详情、订阅设置、取消订阅。取消会先确认,可勾选同时删除
  对应下载文件夹(默认不勾选)。卡片显示新集 badge。空态说明如何订阅。

- **设置(对话框)**:宽 480,不是页面。行式表单:外观(分段控件,立即生效)、
  自动下载(总开关 + 字幕语言/画质分段控件,默认「简体 · 1080p」,应用于「跟随全局」订阅)、
  下载目录(路径 + 只提供"选择文件夹",默认 `~/Videos`)、上传限速、数据目录(路径 + 打开)、
  关于(版本 + 检查更新 + 关于按钮),分组之间用 1px 分隔线,不嵌套卡片;只保留路径这类
  必要信息,不写解释性长句。底部"关闭",Escape 与背景点击同样关闭。

## Gallery

`screens/gallery.rs` 是设计系统的评审页:每个控件的所有变体、尺寸、状态,
在浅色与深色下都能看到。新控件先加到这里,评审通过后功能才能用。

## 评审清单

上述设计系统边界(禁止在 `src/ui/` 外直接读取 `theme()`、使用 `tokens::`、直接调用 `nsh_base::` 或硬编码几何与字面量色值)以及 `ui/tokens.rs` 与 `theme.json` 的键一致性由 `crates/app/tests/design_boundary.rs` 自动校验(`cargo test` / CI 会直接拦截)。

提交界面改动前:

- 颜色、圆角、字号、间距全部来自 token 或 Tailwind 刻度?
- 控件包了对应的 `nsh_base` 元素,而不是手搭?
- hover / active / focus-visible / disabled / selected 都有?
- 键盘能到达每个操作,焦点环可见,Escape 能关闭浮层?
- 浅色与深色都看过?
- 长列表用了 `List` / `virtual_list`,行状态按 id 存在数据里?
- 文字容器能随字号增长?
