# 华荣仓储后台 · UI 设计规范

> 版本：v1.0（对应分支 `feat/ui-brand`，基线提交 `31804ec`）
> 适用范围：`admin-web/`（Vue 3 + TypeScript + Element Plus）
> 事实来源：`仓库后台管理系统原型.html`（布局与交互基线）、`后台登录.html`、`仓库出入库管理系统需求文档.md` v2.0
> 唯一落地文件：`admin-web/src/styles.css`（设计 token 全部是 `:root` 下的 CSS 变量）

本规范只约束视觉层。权限、角色、业务流程口径以 PRD v2 第 3.1.1 节为准，不在本文范围内。

---

## 1. 品牌资产

### 1.1 文件清单

| 文件 | 尺寸 | 用途 | 说明 |
| --- | --- | --- | --- |
| `admin-web/src/assets/brand/logo-original.jpeg` | 194 × 110 | 品牌原始文件（存档） | 用户提供的原图，未压缩、未改色、未裁切，仅做入库 |
| `admin-web/src/assets/brand/logo-on-light.png` | 183 × 80 | 浅底 / 白底场景 | 由原图去白底得到的透明 PNG，保留原色 |
| `admin-web/src/assets/brand/logo-on-dark.png` | 183 × 80 | 深底场景（侧栏） | 同一轮廓的反白单色版（纯 `#FFFFFF`），透明底 |
| `admin-web/src/assets/brand/logo-mark-on-dark.png` | 50 × 80 | 窄屏侧栏（≤ 860px） | 只保留双箭头图形标记的反白版 |

### 1.2 使用位置

| 位置 | 组件 | 资源 | 显示尺寸 |
| --- | --- | --- | --- |
| 侧栏顶部 | `LayoutView.vue` `.logo .logo-full` | `logo-on-dark.png` | 宽 152px，高按 183:80 自适应（≈ 66px） |
| 侧栏顶部（≤ 860px） | `LayoutView.vue` `.logo .logo-mark` | `logo-mark-on-dark.png` | 宽 30px，高 48px |
| 登录卡 | `LoginView.vue` `.login-logo` | `logo-on-light.png` | 宽 188px，高自适应（≈ 82px） |

图片一律用 `width` + `height: auto` 或显式等比宽高，禁止设置固定高度造成拉伸。

### 1.3 Logo 使用规范

**安全区**

- 四周留白 ≥ 图形标记（双箭头）宽度的 50%。按 152px 宽的全标计算，约 21px。
- 侧栏内已由 `.logo { padding: 0 10px 18px }` 提供左右 10px + 容器 12px 的留白，不要再压缩。
- 登录卡内 logo 与下方标题的间距固定 18px（`.login-logo { margin-bottom: 18px }`）。

**最小尺寸**

- 横版全标最小宽度 120px（≈ 高 52px）。低于该宽度改用 `logo-mark-on-dark.png`。
- 图形标记最小宽度 24px。
- 单色反白版仅用于深色底（侧栏 `--nav`）。

**禁止事项**

1. 不拉伸、不压扁：只能等比缩放，禁止单独改宽或高。
2. 不改色：浅底用 `logo-on-light.png` 原色，深底用 `logo-on-dark.png` 反白；不得把主色改成 `--brand`、`--green` 之外的色，也不得给 logo 加描边、发光、渐变。
3. 不加不透明底块：logo 本身已是透明底，不要额外套白色圆角矩形或卡片。侧栏与登录卡均直接叠在背景上。
4. 不使用低分辨率放大：原始素材仅 194 × 110，显示宽度不得超过 200px，否则边缘发虚。
5. 不与其它标识并排拼贴（如 GLORY 字样 + 自制中文副标题），副标题只能用文字排版，放在 logo 下方。
6. 不在照片、纹理或高饱和彩色底上使用。

**素材风险提示**

现有 logo 为 194 × 110 的 JPEG，属于压缩后的低分辨率位图，暗部被压到接近黑色（字标实测 `#0C155A`，局部已压到 `#0A0E40`）。后续如能拿到 AI/SVG 或 ≥ 800px 的 PNG 源文件，应替换 `logo-on-light.png` / `logo-on-dark.png` / `logo-mark-on-dark.png` 三份派生图，尺寸与路径保持不变即可，样式无需改动。

---

## 2. 色板

### 2.1 取色过程

从 `logo-original.jpeg` 的实际像素取色（对非白像素做 k-means 聚类 + 分区域统计）：

| 区域 | 采样结果 | 结论 |
| --- | --- | --- |
| GLORY 字标 / 上弧箭头 | 主簇 `#0E1658`，中位 `#0C155A`，亮部 `#101B79` | 深藏青，色相约 234° |
| 左下弧箭头（墨绿） | 内部 `#1F2D1A`，边缘 `#354C1D` / `#1C2621` | 墨绿偏橄榄，色相 92°–155° |
| 中文「华荣物流」 | `#07080A` 附近 | 近黑，直接沿用正文色 `--ink` |

原图分辨率低、JPEG 暗部被压黑，墨绿的色相不稳定，因此落地色在保持色相的前提下统一提亮到可读亮度，形成下面的 token。

### 2.2 品牌色

| Token | 色值 | 用途 |
| --- | --- | --- |
| `--brand` | `#0C1B55` | 主色·深藏青：主按钮、链接、选中态、进度条、胶囊文字、单据强调 |
| `--brand-strong` | `#091240` | 主色深阶：按钮 active / 按下 |
| `--brand-soft` | `#E9EDF8` | 主色浅底：角色胶囊、主色标签底色 |
| `--brand-line` | `#C9D3EC` | 主色浅底描边 |
| `--green` | `#245B33` | 辅助色·墨绿：成功态、正向趋势、强调 |
| `--green-strong` | `#1A4526` | 墨绿深阶 |
| `--green-soft` | `#E7F0E9` | 成功标签底色 |

### 2.3 中性色与底板

| Token | 色值 | 用途 |
| --- | --- | --- |
| `--bg` | `#F4F6F9` | 页面底色 |
| `--panel` | `#FFFFFF` | 卡片、表格、顶栏底色 |
| `--line` | `#E4E8EF` | 常规分隔线、输入框描边 |
| `--line-soft` | `#EEF1F6` | 表格行线、卡片内分隔 |
| `--ink` | `#151A21` | 正文、表内主数据 |
| `--ink-2` | `#5B6572` | 次要文字、表单标签 |
| `--ink-3` | `#656E7A` | 弱化文字、表头、KPI 标签、辅助说明 |

### 2.4 侧栏（深底）

| Token | 色值 | 用途 |
| --- | --- | --- |
| `--nav` | `#070F38` | 侧栏底色（主色再压暗的深藏青） |
| `--nav-2` | `#131C4E` | 导航 hover 底 |
| `--nav-on` | `#1C3A8C` | 导航选中底、侧栏头像底 |
| `--nav-ink` | `#B4C1D4` | 导航常态文字 |
| `--nav-ink-2` | `#8E9DB1` | 侧栏弱化文字（副标题、角色说明、底部链接） |
| `--nav-line` | `rgba(255,255,255,.09)` | 侧栏分隔线 |

选中态除底色外叠加 3px 内侧指示条 `#8FA4E8`（`box-shadow: inset 3px 0 0 0 #8FA4E8`），保证在深底上可辨识。

### 2.5 语义色

| Token | 色值 | 浅底 | 用途 |
| --- | --- | --- | --- |
| `--warn` | `#9C5C00` | `--warn-soft #FDF4E3` | 警告、待处理、超 30 天未出库 |
| `--danger` | `#C0392B` | `--danger-soft #FDECEA` | 危险、超期、作废、删除 |
| `--accent` | `#1F4A9E` | `--accent-soft #EAEEF8` | 信息提示、转仓中等中性流程态 |

语义色与主色的关系：主色（藏青）负责“品牌与交互”，墨绿负责“成功/正向”，橙色负责“需关注”，红色负责“阻断/超期”。信息蓝是主色同族提亮版，只用于流程中性态，不与主色同时出现在同一控件里。

### 2.6 对比度（WCAG 2.1）

| 组合 | 前景 | 背景 | 对比度 | 结论 |
| --- | --- | --- | --- | --- |
| 正文（卡片） | `#151A21` | `#FFFFFF` | 17.48:1 | AA 通过 |
| 正文（页面底色） | `#151A21` | `#F4F6F9` | 16.14:1 | AA 通过 |
| 次要文字（卡片） | `#5B6572` | `#FFFFFF` | 5.92:1 | AA 通过 |
| 次要文字（页面底色） | `#5B6572` | `#F4F6F9` | 5.47:1 | AA 通过 |
| 弱化文字（卡片） | `#656E7A` | `#FFFFFF` | 5.17:1 | AA 通过 |
| 弱化文字（表头 `#F8FAFC`） | `#656E7A` | `#F8FAFC` | 4.94:1 | AA 通过 |
| 弱化文字（页面底色） | `#656E7A` | `#F4F6F9` | 4.77:1 | AA 通过 |
| 主色文字 / 链接 | `#0C1B55` | `#FFFFFF` | 16.11:1 | AA 通过 |
| 主色文字（页面底色） | `#0C1B55` | `#F4F6F9` | 14.88:1 | AA 通过 |
| 主色胶囊文字 | `#0C1B55` | `#E9EDF8` | 13.76:1 | AA 通过 |
| 主按钮文字 | `#FFFFFF` | `#0C1B55` | 16.11:1 | AA 通过 |
| 主按钮 hover 文字 | `#FFFFFF` | `#1A2F74` | 12.33:1 | AA 通过 |
| 主按钮 active 文字 | `#FFFFFF` | `#091240` | 17.92:1 | AA 通过 |
| 侧栏导航文字 | `#B4C1D4` | `#070F38` | 10.15:1 | AA 通过 |
| 侧栏选中文字 | `#FFFFFF` | `#1C3A8C` | 10.33:1 | AA 通过 |
| 侧栏弱化文字 | `#8E9DB1` | `#070F38` | 6.71:1 | AA 通过 |
| 侧栏选中指示条（非文本） | `#8FA4E8` | `#070F38` | 7.62:1 | ≥3:1 通过 |
| 侧栏选中底 vs 侧栏底（非文本） | `#1C3A8C` | `#070F38` | 1.79:1 | 底色对比不足，由指示条 + 白色文字补足 |
| 成功标签文字 | `#245B33` | `#E7F0E9` | 6.89:1 | AA 通过 |
| 成功文字（卡片） | `#245B33` | `#FFFFFF` | 8.02:1 | AA 通过 |
| 警告标签文字 | `#9C5C00` | `#FDF4E3` | 4.87:1 | AA 通过 |
| 警告文字（卡片） | `#9C5C00` | `#FFFFFF` | 5.32:1 | AA 通过 |
| 危险标签文字 | `#C0392B` | `#FDECEA` | 4.76:1 | AA 通过 |
| 危险文字（卡片） | `#C0392B` | `#FFFFFF` | 5.44:1 | AA 通过 |
| 信息标签文字 | `#1F4A9E` | `#EAEEF8` | 7.14:1 | AA 通过 |
| 占位符 / 禁用文字 | `#A8B1BD` | `#FFFFFF` | 2.17:1 | WCAG 豁免（禁用态） |

计算方式：sRGB 相对亮度 + `(L1+0.05)/(L2+0.05)`。正文与次要文字均要求 ≥ 4.5:1，非文本控件边界要求 ≥ 3:1。

---

## 3. 字号层级

基准字体栈：`--el-font-family` = `"PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", -apple-system, "Segoe UI", sans-serif`；数字列使用 `font-variant-numeric: tabular-nums`（`.mono` / `.amount`）。

| 层级 | 字号 | 字重 | 行高 | 用途 |
| --- | --- | --- | --- | --- |
| 数字看板 | 25px | 750 | 1.2 | `.kpi .val` 主指标 |
| 页面标题（登录） | 24px | 750 | 1.35 | `.login-card h1` |
| 区块大数 | 22px | 700 | 1.3 | `.summary-item strong` |
| 单据金额 | 30px | 800 | 1 | `.bdash-amount b` |
| 顶栏标题 | 15.5px | 700 | 1.4 | `.topbar h1` |
| 卡片标题 / 弹窗标题 | 13.5–14.5px | 650 | 1.5 | `.card-h h2`、`.el-dialog__title` |
| 正文 / 表格 | 12.5–13.5px | 400 | 1.6 | `body`、`.el-table`、表单 |
| 次要说明 | 12px | 400 | 1.6 | `.muted`、`.hint`、`.form-tip` |
| 标签 / 表头 | 11–11.5px | 600 | 1.65 | `.pill`、`.el-tag`、`th` |
| 侧栏英文副标 | 10px | 400 | 1.5 | `.logo small`，字距 0.18em |

规则：正文最小 12px；低于 12px 只允许用于标签、表头、序号等非连续阅读内容，且必须使用 `--ink-2` 及以上深度的颜色。

---

## 4. 间距层级

以 4px 为步长的紧凑型后台栅格：

| Token 语义 | 值 | 出现位置 |
| --- | --- | --- |
| 页面内边距 | 20px 24px 40px | `.content` |
| 窄屏页面内边距 | 16px | `.content`（≤ 900px） |
| 卡片内边距 | 14px 16px | `.card-b`、`.el-card__body` |
| 卡片间距 | 12px | `.kpis`、`.card`、`.grid2` |
| 表格单元格 | 7px 竖向 / 12px 横向 | `.el-table td/th`、`.el-table .cell` |
| 控件间距 | 10px | `.toolbar`、`.filters` |
| 侧栏内边距 | 20px 12px 14px | `.side` |
| 导航项 | 9px 12px，间距 2px | `.nav button` |

结构宽度：侧栏 216px（≤ 860px 收为 62px）、顶栏高 56px、内容最大宽 1240px。

---

## 5. 圆角与阴影

| Token | 值 | 用途 |
| --- | --- | --- |
| `--el-border-radius-base` | 7px | 按钮、输入框、导航项、小卡片 |
| `--el-border-radius-small` | 6px | 小按钮、分页、侧栏底部链接 |
| 卡片 | 10px | `.card`、`.kpi`、`.el-card` |
| 弹窗 / 登录卡 | 12px | `.el-dialog`、`.login-card` |
| 胶囊 | 20px（`--el-tag-border-radius`） | 状态标签、角色胶囊 |
| 单据预览 | 16px | `.bdash` |

| 阴影 | 值 | 用途 |
| --- | --- | --- |
| 卡片 | 无（仅 1px 描边） | 后台主界面保持克制 |
| 登录卡 | `0 18px 44px -24px rgba(16,24,40,.35)` | 页面唯一强调层 |
| 弹窗遮罩 | `backdrop-filter: blur(1px)` | `.el-overlay` |
| 分段控件选中 | `0 1px 3px rgba(16,24,40,.1)` | `.seg button.on` |

原则：常规卡片不用阴影，靠 `--line` 描边分层；只有浮层（弹窗、下拉、登录卡）使用阴影。

---

## 6. 组件状态色

### 6.1 按钮

| 类型 | 常态 | hover | active | 文字 |
| --- | --- | --- | --- | --- |
| 主按钮 | `#0C1B55` | `#1A2F74` | `#091240` | `#FFFFFF`，600 |
| 主按钮（plain） | 白底 + 主色文字 + 浅主色描边 | `--el-color-primary-light-9` 底 | — | `--brand` |
| 次按钮 | `#FFFFFF` + 1px `#E4E8EF` | 文字转主色、描边 `--el-color-primary-light-7`、底 `--el-color-primary-light-9` | — | `--ink-2` |
| 文字按钮（链接） | `--brand` | `--el-color-primary-light-3 #555F88` | — | 主色 |
| 危险文字按钮 | `--danger` | Element Plus 危险浅阶 | — | — |
| 成功文字按钮 | `--green` | Element Plus 成功浅阶 | — | — |

尺寸：默认高 30px、小号 24px、大号 34px；圆角 7px / 6px；字号 12.5px（小号 11.5px）。

### 6.2 输入框

| 状态 | 表现 |
| --- | --- |
| 常态 | 白底，1px `#E4E8EF` 内描边 |
| hover | 描边 `#C4CEDB` |
| focus | 描边 `#7E8FC0` + 3px `rgba(12,27,85,.10)` 光晕 |
| 错误 | `--danger` 描边（Element Plus 默认 token 已随主色更新） |

### 6.3 状态标签（`.pill` / `.el-tag`）

| 语义 | 文字 | 底色 | 使用场景 |
| --- | --- | --- | --- |
| 成功 / 正常 | `--green #245B33` | `--green-soft #E7F0E9` | 已完成、在库、正常 |
| 警告 / 关注 | `--warn #9C5C00` | `--warn-soft #FDF4E3` | 待复核、30–60 天、容量紧张 |
| 危险 / 超期 | `--danger #C0392B` | `--danger-soft #FDECEA` | 超期、作废、异常 |
| 信息 / 流程中 | `--accent #1F4A9E` | `--accent-soft #EAEEF8` | 转仓中、待审批 |
| 中性 | `--ink-3 #656E7A` | `#F0F2F5` | 已归档、无动作 |

标签统一胶囊形态（高 20px，字号 11px，字重 600，小号高 18px），不叠加描边。

### 6.4 进度条 / 容量条

- 轨道 `#EEF1F6`，填充 `--brand`，高 6px，圆角 3px。
- 超限（≥ 90%）填充改用 `--danger`；80–90% 用 `--warn`。数值仍以文本显示，避免只靠颜色传达。

### 6.5 表格

- 表头底色 `#F8FAFC`，文字 `--ink-3 #656E7A`、11.5px、600、字距 0.02em。
- 行高由 7px 上下内边距决定；行分割线 `--line-soft`；无竖向边框。
- hover 行底 `#FBFCFE`；选中行随 Element Plus `--el-table-row-hover-bg-color`。

### 6.6 侧栏导航

| 状态 | 表现 |
| --- | --- |
| 常态 | 文字 `--nav-ink #B4C1D4`，透明底 |
| hover | 底 `--nav-2 #131C4E`，文字 `#FFFFFF` |
| 选中 | 底 `--nav-on #1C3A8C`，文字 `#FFFFFF` 600，左侧 3px `#8FA4E8` 指示条 |

### 6.7 Element Plus 变量映射

主色派生值按“向白色混合 30/50/70/80/90%”计算，与 Element Plus 生成规则一致：

| 变量 | 值 |
| --- | --- |
| `--el-color-primary` | `#0C1B55` |
| `--el-color-primary-light-3` | `#555F88` |
| `--el-color-primary-light-5` | `#868DAA` |
| `--el-color-primary-light-7` | `#B6BBCC` |
| `--el-color-primary-light-8` | `#CED1DD` |
| `--el-color-primary-light-9` | `#E7E8EE` |
| `--el-color-primary-dark-2` | `#091240` |
| `--el-color-success` | `#245B33`（含 light-3/5/7/8/9、dark-2） |
| `--el-color-warning` | `#9C5C00`（含 light/dark 派生） |
| `--el-color-danger` / `error` | `#C0392B`（含 light/dark 派生） |
| `--el-color-info` | `#656E7A`（含 light/dark 派生） |

`--el-text-color-secondary` 同步改为 `#656E7A`，保证表头与辅助文字达到 AA。Element Plus 默认的成功绿（`#67C23A` 系）属于旧品牌残留，已用墨绿系整体覆盖，不要在业务代码里再引用默认色。

### 6.8 结算单预览（`.bdash`）

打印单预览是独立视觉块，使用局部变量：`--d-green #245B33`、`--d-green-dk #1A4526`、`--d-gold #A4813F`，页眉为藏青浅渐变（`#F6F8FD → #EEF1FA → #E9EEF8`）。旧版的 `#0F7A5A` / `#15805F` 系列已全部移除。

---

## 7. 开发约定

1. 新增颜色前先查本文色板；确实需要新色时，先在 `styles.css` 的 `:root` 增加 token，再在组件里引用，禁止在 `.vue` 里写死十六进制值（当前 `admin-web/src` 下的 `.vue` 文件已无硬编码色值）。
2. 侧栏相关一律用 `--nav-*`，不要用 `--brand`：侧栏底 `#070F38` 与主色 `#0C1B55` 明度接近，直接叠主色会导致选中块不可辨。
3. 语义色只表达状态，不用于装饰；同一屏内状态色不超过 3 种。
4. 改视觉后必须 `cd admin-web && npm run build` 通过（含 `vue-tsc --noEmit`）。
5. 不引入新的 UI 框架或图表库，不提交 `dist/`。

---

## 8. 变更记录

| 版本 | 变更 |
| --- | --- |
| v1.0 | 引入 GLORY 华荣物流 logo（原图 + 浅底透明版 + 深底反白版 + 窄屏图形标记）；主色由仓库绿 `#0F6B4F` 改为 logo 深藏青 `#0C1B55`，辅助色定为墨绿 `#245B33`；侧栏、链接、进度条、单据预览、Element Plus 全量主题变量同步；弱化文字 `#8B95A3 → #656E7A`、警告 `#B26A00 → #9C5C00` 以满足 AA。 |
