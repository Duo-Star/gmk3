# GeoMKY 3

<p align="center">
  <img src="assets/branding/geomky-icon-primary.svg" width="20%"/>
</p>

扩展欧氏几何可视化和探索软件，基于复齐次坐标，以自由射影视角显示，专为圆锥曲线设计

> 在线使用 -> **[open GeoMKY 3](https://gmk3.mduo.cloud/)**

## 官网 geomky.cloud

<div align="center">
  <table>
    <tr>
      <td width="460" valign="middle">
        <a href="https://geomky.cloud/">
          <img src="site/assets/branding/og-image.png" alt="Geomky OG Image" width="460" />
        </a>
      </td>
      <td valign="middle" align="left">
        <ul>
          <li><strong><a href="https://geomky.cloud/">主页</a></strong></li>
          <li><a href="https://www.geomky.cloud/wiki/">维基</a></li>
          <li><a href="https://www.geomky.cloud/gallery/">画廊</a></li>
          <li><a href="https://www.geomky.cloud/examples/">示例库</a></li>
          <li><a href="https://www.geomky.cloud/gmk3_doc/">文档</a></li>
        </ul>
      </td>
    </tr>
  </table>
</div>


---

## 图片

![用户可以轻松使用射影视角看见「圆心对圆的极线是无穷远直线」](doc/res/Screenshot_0.png)

<p align="center">
  <img src="doc/res/Screenshot_1.png" width="48%"/>
  <img src="doc/res/Screenshot_2.png" width="45.5%" />
</p>

更多图片：**[前往画廊](doc/gallery.md)** 或 

## 命令式数值计算几何

1. 给`射影平面`添加`无穷远直线`以及两个`虚圆点`
2. 使用`矩阵`和`齐次坐标`表示`圆锥曲线、点、直线`，基于复数计算
3. `复生量`抽象

这是最完美的几何环境，没有任何边界情况和分支
确定复杂度，结构和坐标无关，还有按照射影几何的成对关系自然抽象

## 为什么选择 GMK3

1. 文本指令驱动，易于传播交流和与 ai 协作
2. 射影自由视角，无穷远对象触目可及
3. 扩展欧氏几何平面可以消除传统几何的不连续，附庸条件
4. 专为圆锥曲线，射影几何，经典几何设计，相比 ggb 支持更多多多多多多操作，对偶量拥有独立抽象
5. 高性能和小体积，小的运行时开销
6. 全局时间参数 `T!` 驱动动画：任意时间点可 O(1) 定位并单遍求值，与全函数、无环依赖、图灵不完备（求值必然停机）自然融合

## 几何推理与形式化

几何证明是当前版本 GMK3 的预期目标，目前正在使用 Lean 进行形式化研究。

## 用户界面

使用 egui wgpu 层高性能绘制射影视角和扩展欧几里得平面
将采用与 GeoGebra 类似的快速几何构建操作方式，按照类似 office 的方式经过深思熟虑操作方式重构

`.gmk3` 源码支持 `//`、`/* */` 与整行 `#` 注释，注释随文档保存/导出，并可在对象列表就地编辑。


## GeoMKY 从这里走来！

> **[gmk1 ^ Duo-Star/gmk1](https://github.com/Duo-Star/gmk1)**
> 
> 2024 初代版本，创作于高中刚开始学圆锥曲线的时光，回忆满满！

> **[gmk2 ^ Duo-Star/gmk2](https://github.com/Duo-Star/gmk2)**
> 
> 2025 一年后用 Flutter 重写，但半途而废了

> **[gmk3 ^ Duo-Star/gmk3](https://github.com/Duo-Star/gmk3)**
> 
> 扩展欧氏几何可视化和探索软件，基于复齐次坐标；以自由射影视角显示，专为圆锥曲线设计
> 几何自动推理和证明

## 人工智能合作

本项目不是纯古法编程：
代码库**含有 ai 生成代码和文档**，但这不影响代码质量
事实上，我（Duo）将会持续保证工程严谨，架构清晰可持续，性能和运行时开销，程序行为在人类掌握之中

开发文档：[doc/work/README.md](doc/work/README.md)（架构 / 几何 / UI / 操作栏 / 工作流 / 决策）

## 开始

| 运行                 | 命令                    |
|----------------------|-------------------------|
| web 调试             | `trunk serve --open`    |
| web 打包             | `trunk build --release` |
| 桌面 CLI             | `cargo run --bin gmk3-cli -- --help` |
| 方法目录生成/校验    | `python3 tools/gen_method_catalog.py` / `python3 tools/gen_method_catalog.py --check` |
| 官网/维基预览        | `cd site && npx serve .` |
| 官网/维基构建        | `cd site && python3 scripts/gen_method_wiki.py && python3 scripts/validate_wiki_dsl.py && python3 scripts/build_wiki.py && python3 scripts/gen_sitemap.py` |
| 本地平台发布模式运行 | `cargo run --release`   |


## TODO

- [x] geomky.cloud
- [ ] gmk3 _2img
  - [ ] _2svg 
  - [x] _2png 
  - [ ] _2pdf
- [ ] ai
- [x] gmk3 in web
- [ ] gmk3 in md
- [ ] puzzle
- [ ] api 1.0
- [x] 投掷代数示例
- [x] ink style
- [x] T! animation

## 协议

> GNU AFFERO GENERAL PUBLIC LICENSE Version 3
> 
> **[LICENSE](LICENSE)**
