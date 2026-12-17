# 注释（Comments）

> 注释是 `.gmk3` 源码的一部分，但不是几何 IR 的一部分。
> 目标：导出不丢注释、对象列表可显示/编辑，同时不让注释规则污染解算、拾取和 SSA。

## 1. 设计结论

注释采用**语句级 trivia**模型，而不是独立注释对象序列：

- 每条源码构造行最多两段注释：
  - `above`：构造行上方，独立显示；
  - `inline`：构造行末，在构造行内部换行显示。
- 多输出方法的一整行只对应一组注释，挂在**组首**（`out_index == 0`）。
- 文档最后一条构造之后的注释放在 `Monkey::tail_note`。
- 注释随所属语句组删除；文档尾注释独立保留。
- 空注释不存储。

这样只有三条核心规则，没有注释 ID、注释索引、独立锚点或可重排列表。

## 2. IR

```rust
pub struct StmtNotes {
    pub above: Option<Box<str>>,
    pub inline: Option<Box<str>>,
}

pub struct Stmt {
    // ...几何字段...
    pub notes: Option<Box<StmtNotes>>,
}

pub struct Monkey {
    // ...几何字段...
    tail_note: Option<Box<str>>,
}
```

要点：

- `Stmt` 上只多一个 `Option<Box<StmtNotes>>`：无注释时是空指针，不占注释文本空间。
- 注释文本可含 `\n`；不存“行注释 / 块注释”类型，导出时按是否多行选择语法。
- 只有组首持有 `notes`；`notes_of(id)` 会先归一化到组首。
- 注释不参与 `solve`、`draw`、`pick`、`ObjectId` 分配或依赖关系。

### 公共 API

```rust
monkey.note(id, NoteSlot::Above) -> Option<&str>
monkey.note(id, NoteSlot::Inline) -> Option<&str>
monkey.set_note(id, slot, text)       // 空文本删除槽位
monkey.tail_note() -> Option<&str>
monkey.set_tail_note(text)            // 空文本删除
monkey.notes_of(id) -> Option<&StmtNotes>
monkey.group_head(id) -> ObjectId
```

`set_note` 会规范化文本：统一换行、裁掉整体首尾空白和每行行尾空白；空文本直接删除槽位。

## 3. 语法

支持：

```gmk3
// 行注释
# 整行注释（旧格式，仍然保留）
/* 块注释 */
/* 跨行
   块注释 */
```

两条合法位置：

```gmk3
/* aaa
bbbbbb
ccc */
lcd: l_join_d_d C D

A: d_xy_f_f 5 4 #navy /*  i love gmk3 
yes */
pp: d_meet_l_l lm ln #witch 1.6 // 将会落在圆锥曲线上
```

规则：

- 独立注释（本行在注释前没有代码）在解析时归到**下一条语句组上方**。
- 行末注释（本行在注释前已有代码）归到**当前语句组行末**。
- 同一组前的连续独立注释合并成一段；同一行多个行末注释也合并成一段。
- 文件首行 `// gmk3 <版本>` 是版本头，不进入注释 IR；导出时始终重新生成。
- 块注释只能按 C 风格非嵌套扫描；未闭合产生结构化诊断 `UnterminatedBlockComment`。
- 解析注释时把源码中的注释字符替换为空格，保留换行与列位置，因此既有诊断行号/列号不变。

## 4. 解析流程

`src/monkey/gmk.rs`：

```text
原文
 └─ scan_source
      ├─ 剥离 //、/* */、整行 #
      ├─ 记录 RawComment { text, start_line, end_line, trailing }
      └─ 返回净化后的按行源码（列位置不变）
 └─ 按旧逻辑逐行解析构造
 └─ attach_comments
      ├─ trailing → 对应源码行的语句组 inline
      ├─ 独立注释 → 下一条语句组的 above（连续合并）
      └─ 没有下一条语句 → tail_note
```

行末注释通过 `line_to_group` 直接找到该源码行产生的组首，不需要名字或字符串查找。

## 5. 导出

`src/monkey/gmk.rs`：

- 单行注释：`// text`
- 多行注释：`/* text...\n... */`
- 行末单行：语句行尾 ` // text`
- 行末多行：语句行尾 ` /* text...\n... */`
- 文档尾注释按独立注释输出。

注释正文中的 `*/` 会写成 `* /`，避免提前闭合块注释。这是唯一会改变注释字面内容的边界情况。

导出顺序严格为：

```text
版本头
每组：above → 语句行（含 inline）→
tail_note
```

## 6. UI

### 对象列表

`src/gmk3_app/app/gui/object_list.rs::draw_object_list` 按组渲染：

- `above`：构造行之前，独立一行，占满对象列表宽度；与构造行之间用横虚线分隔。
- 构造行：保持原有 telescope / 方法名 / 实参布局。
- `inline`：构造行内部、构造内容下方，**无论宽度是否足够都强制换行**。
- `tail_note`：列表末尾。

注释块由 `src/gmk3_app/components/comment.rs` 绘制：

- 背景色 = `Palette::Atom.chip(dark)`，与实数 telescope 完全一致；
- 文字色 = `Palette::Atom.on_chip(dark)`；
- 自动换行、圆角、内边距与 telescope 风格一致。

### 就地编辑

`Gmk3App` 持有：

```rust
comment_edit: Option<CommentEdit>
```

`CommentEdit` 记录编辑来源、目标、缓冲文本与是否请求焦点：

```rust
enum NoteSurface {
    Objects,
    Properties,
}

enum NoteTarget {
    Above(ObjectId),
    Inline(ObjectId),
    Tail,
}
```

对象列表和属性栏共用同一套状态；同一个目标只在一个 surface 显示编辑器，
跨 surface 点击时先提交旧缓冲，避免双焦点与丢字。

属性栏在构造解释之后增加「注释」区：

- 上方注释；
- 行末注释。

有注释显示 comment block，没有则显示「点击添加…」占位块；点击进入同一套就地编辑。

行为：

- 点击注释块进入编辑。
- 多行 `TextEdit`；Enter 是注释内换行。
- Esc 或失去焦点时提交并退出。
- 退出时文本为空 → 删除该槽位。
- 切换编辑目标时先提交旧编辑，避免丢字。
- 编辑期间全局快捷键让位于文本输入。

### 右键 / 长按菜单

在构造行的 `:`、方法名、行尾小空白区挂 `context_menu`：

- **上方新增注释**：已有 `above` 时置灰；
- **行末新增注释**：已有 `inline` 时置灰；
- **构造详情**：打开详情弹窗。

telescope 本体不挂这个菜单，仍负责选中对象。

### 构造详情

当前 `Gmk3App::draw_construction_details` 显示：

- 标题「构造详情」；
- 方法别名与规范方法名；
- 占位正文「我没写」。

后续应在 `MethodDef` 增加可选词条，并让同一词条用于操作栏按钮 tooltip。

## 7. 生命周期

- 新对象：`notes = None`。
- 修改注释：`set_note` 规范化后写入组首。
- 删除对象：整组删除，组上的注释一起删除；`tail_note` 保留。
- 导入 / 新建 / 加载示例：清空正在编辑状态与详情弹窗。
- 导出 / 导入往返：注释文本与槽位保持一致。

## 8. 性能

- 无注释：每条语句只多 8 字节空指针。
- 有注释：只有组首分配一个 `Box<StmtNotes>`，内部两段 `Box<str>`。
- 解算、绘制、拾取、ID 重映射完全不访问注释。
- 每帧对象列表才读取注释；注释块布局只针对实际存在的注释文本。
- 解析阶段多一次 O(源码字符数) 的注释扫描；相对几何解析可以忽略。

## 9. 测试

- `monkey/gmk.rs`
  - 行注释、块注释、整行 `#`、行末注释往返；
  - 连续独立注释合并；
  - 多输出注释只存组首、只导出一次；
  - 未闭合块注释诊断；
  - 版本头不进入注释。
- `monkey/mod.rs`
  - `set_note` / `set_tail_note` 写入、清除、规范化；
  - 组首归一化；
  - 删除组时注释随组删除，尾注释保留。
- `gmk3_app/components/comment.rs`
  - 注释块与编辑器 headless 渲染。
- `gmk3_app/components/code_editor.rs`
  - `//`、`/* */`、整行 `#` 均为注释绿且不丢字符。

## 10. 非目标

- 不做通用源码保留（空行、缩进、注释原始书写位置不保证逐字节还原）。
- 不做注释独立重排 / 跨语句拖动。
- 不为注释分配 `ObjectId`，注释不可被画布拾取，也不进入几何依赖图。
