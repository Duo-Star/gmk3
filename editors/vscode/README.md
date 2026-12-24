# gmk3 VSCode 高亮

`editors/vscode/` 是一个最小的 VSCode 语法高亮扩展，为 `.gmk3` 文件提供基本着色（不追求与画布对象颜色一致）。

## 高亮内容

| 元素 | 例子 |
|---|---|
| 行注释 `//`、整行 `#`、块注释 `/* */` | `// 标题`、`# 注释` |
| 分区头 | `[document]`、`[geometry 名字]`、`[views 名字]` |
| 视图关键字 | `view`、`active` |
| 键名 / `=` | `mode=`、`center=`、`active=` |
| 方法名（含下划线） | `d_xy_f_f`、`l_join_d_d`、`c_conic_cdh_d_d_d` |
| 属性区（`#` 之后） | `# ube`、`# red dashed hidden` |
| 颜色 / 线型 / 样式 token | `ube`、`dashed`、`label_hidden` |
| 内置常量 / 符号 | `XA!`、`YA!`、`INF!`、`I!`、`J!`、`T!` |
| 数字 | `-1.5`、`2e-3`、`1,0,0` |
| 字符串 | `name="主视图"` |

## 本地运行

1. 用 VSCode 打开 `editors/vscode/` 目录；
2. 按 `F5`（Run gmk3 Extension）打开 Extension Development Host；
3. 在新窗口里打开任意 `examples/*.gmk3` 查看效果。

## 打包安装

```bash
cd editors/vscode
npx @vscode/vsce package
code --install-extension gmk3-0.1.0.vsix
```

## 文件

```
editors/vscode/
├── package.json                    扩展清单（语言 + 语法）
├── language-configuration.json     注释、括号、自动闭合
├── syntaxes/gmk3.tmLanguage.json   TextMate 语法
└── .vscode/launch.json             F5 运行扩展
```

语法以 `doc/work/geometry.md` 的 DSL 为准；DSL 变化时同步更新 `syntaxes/gmk3.tmLanguage.json`。
