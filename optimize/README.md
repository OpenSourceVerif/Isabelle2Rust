# RustLight Stage 2 所有权优化器

`cargo-opt` 接受一个 Stage 1 导出的 Cargo 库包。包内各源文件共用 Isabelle 导出的符号表，Parser 构造 `RL_Syntax`，优化器在这棵树上改写，Printer 按原模块路径输出。需要直接处理已解析 AST 的调用方可使用 `stage2::optimize_crate`。旧 `RustModule` 调用方可将 Cargo 依赖路径改为 [optimize/legacy](legacy/Cargo.toml)，这一对照库仍需相邻的 RustLightAST。[调度实现](src/pipeline/mod.rs) · [验收记录](ACCEPTANCE.md)

历史图谱对应重构前的目录。[打开 OA 调用与数据流图谱](oa-atlas.html) · [查看全景 SVG](oa-atlas.svg) · [阅读阶段说明与入口保留条件](FLOW.md)

## 端到端执行流程

```mermaid
flowchart TD
  I["Cargo 包的 src/**/*.rs"] --> P["按顶层项分段，调用生成的 Parser"]
  P --> T["可解析项组成 RL_Syntax 模块，共用符号表"]
  P --> R["原文项与标记模块，保留位置和字节"]
  T --> G["全包定义、导入与调用目标，函数内绑定身份与类型"]
  R -->|可识别的声明与 impl 信息| G
  G --> A["Match 预清理 → Copy 推导与调用专门化"]
  A --> M["Mut 恢复局部赋值"]
  M --> L["LastUse 在当前函数体上反向分析并改写 clone"]
  L --> B["Borrow 在实际改写后的函数体上求参数模式不动点"]
  B --> W["同时适配签名、调用、匹配和必要的取值"]
  W --> S["Match 收尾 → 局部 Binding、Closure、Boolean 清理 → Bound → ComplexType"]
  S --> O["生成的 Printer 按原位置打印各项"]
  O --> F["输出可编译的 Cargo 包"]
  R -->|原文| F
  G -.-> J["analysis-only 输出输入程序的分析 JSON"]
```

| 阶段 | 执行条件和产物 |
| --- | --- |
| 全包分析 | 索引模块、类型、函数、导入、重导出。在函数内按作用域给绑定分配身份。分析报告列出直接调用目标和无法解析的调用。 |
| Copy | 从现有 Copy 信息和字段类型推导派生条件，沿调用关系确定泛型专门化需求。默认裁剪无调用的 `_copy` 版本。 |
| Mut | 用 Thingol 名字后缀寻找候选链，再检查同型、读写关系、借用与重命名后的捕获。满足条件的链改写为局部赋值。 |
| LastUse | 在 Mut 改写后的函数体上逆向考虑实参求值顺序、分支与守卫的后继。使用绑定身份区分同名变量。循环、可能仍活跃的借用和可重复调用的闭包捕获会限制移动。 |
| Borrow | 从候选参数集合开始，结合函数体及被调函数需求逐轮剔除候选，直到集合稳定。按 `Safe` 和 `PreferOwned` 改写，必要时在值边界复制。已知直接调用可转到借用版，原签名的转发入口继续服务于原文调用者、函数值和包外调用。 |
| 结构清理 | 匹配覆盖检查保留各列之间的关联和守卫回退路径。随后整理尾绑定、闭包捕获别名、布尔式和约束，最后生成复杂类型别名。 |

**为什么 LastUse 可以先做。** 它回答的是在当前所有权签名下，这个 clone 是否可以移动。Borrow 接下来分析的正是这个已形成的移动。如果参数变成引用，Borrow 必须证明该使用可以直接借用、合法取值，或应保留原参数签名。这个判断也覆盖赋值右侧、返回值和递归调用。新入口每个函数只执行一遍 LastUse；Borrow 的参数不动点是另一项分析。[LastUse](src/passes/last_use.rs) · [Mut](src/passes/mutation.rs) · [Borrow](src/passes/borrow.rs)

## 文件依赖关系

箭头从提供数据或接口的文件指向使用方。所有 Stage 2 文件均位于本仓库。

```mermaid
flowchart LR
  subgraph S1["RustLightAST 分文件导出"]
    A["RL_Ident、RL_Types、RL_Ops"] --> T["RL_Syntax"]
    T --> P["Parser"]
    T --> Q["Printer"]
  end
  subgraph S2["Isabelle2Rust/optimize/src"]
    V["transform + frontend/symbols.rs<br/>生成类型、遍历、符号表"] --> X["frontend/package.rs + analysis/index.rs<br/>模块、导入、类型与函数索引"]
    X --> Y["analysis/resolve.rs + types.rs + facts.rs<br/>作用域、绑定、类型与函数体事实"]
    Y --> C["copy.rs"]
    Y --> L["passes/mutation.rs + last_use.rs"]
    Y --> B["borrow.rs"]
    Y --> H["passes/cleanup"]
    V --> K["aliases.rs"]
    K --> H
    C --> D["pipeline/mod.rs<br/>全包调度与报告"]
    L --> D
    B --> D
    H --> D
    D --> CLI["bin/cargo-opt.rs<br/>包读取与写出"]
    D --> LIB["lib.rs<br/>公开库入口"]
  end
  T --> V
  P --> D
  Q --> D
```

## 构建与使用

以下命令从工作区根目录执行。前两条命令只需要 Isabelle2Rust 仓库、Rust 1.94.0、Cargo 依赖和 shasum。`oa-frontend` 校验已提交的快照。[重新导出说明](../rustlight/EXPORT.md) 记录了源版本。下面的示例输入来自 RustLightOA，也可以换成 Stage 1 的输出目录。

```sh
make -C Isabelle2Rust oa-frontend
cargo +1.94.0 build --release --locked --manifest-path Isabelle2Rust/optimize/Cargo.toml

oa=Isabelle2Rust/optimize/target/release/cargo-opt
pkg=RustLightOA/tests/fixtures/integrated_tree
"$oa" "$pkg" --roundtrip --out-dir /tmp/oa-roundtrip
cargo +1.94.0 check --offline --manifest-path /tmp/oa-roundtrip/Cargo.toml
"$oa" "$pkg" --analysis-only --analysis-report /tmp/oa-before.json
"$oa" "$pkg" --out-dir /tmp/oa-tree --analysis-report /tmp/oa-after.json
cargo +1.94.0 check --offline --manifest-path /tmp/oa-tree/Cargo.toml
```

`--roundtrip` 和库入口 `stage2::roundtrip` 跳过索引、分析和全部改写。每个解析成功的片段由 Printer 输出，再送回 Parser 检查能否读入。未解析片段按原位置拼回。该检查不比较 AST 相等性。上面的 Cargo 命令负责检查拼好的包。`--roundtrip` 可配合 `--analysis-report` 查看覆盖率，与分析模式及优化开关互斥。

分析模式列出输入函数的绑定、调用和 clone 决定，不写输出包。优化模式的 `functions` 描述输入，`last_use` 记录 Mut 之后的实际决定。`clones_removed` 统计该遍历删除的 clone；Borrow 后续可能为取得拥有值而引入或移除 clone，最终代码的净变化需从输出测量。每个文件另有 `parsed_fragments` 和 `original_fragments`，优化模式还列出保留项的首行。

可独立关闭 `copy`、`mut`、`last-use`、`borrow`、`prefer-owned`、`binding-cleanup`、`closure`、`match-cleanup`，开关形式为 `--disable-名称`。`--keep-unused-copy` 保留未调用的专门化函数。`--disable-closure-cleanup` 仍是 `--disable-closure` 的别名。

适用范围是 Isabelle2Rust 的生成代码。对于结构性 clone，模型假设实例化的泛型遵循生成代码的值语义。Rust 对手写 `Clone` 没有这一保证。优化器识别到具体的自定义 clone 或析构实现时会收紧改写。生成 Parser 无法接收的顶层项保留原文，带原文标记的整个文件按字节复制。


需要从包外多次查看同一个输入时，使用导出包提供的公开借用入口，例如 `ftree_all_borrowed(&tree)`。原按值入口仍可用，适合调用者已经拥有输入且可以交出所有权的情形。两种入口的测量和真实解释器的验收见[性能复核](ACCEPTANCE.md#2026-12-04-生成代码的运行时复核)。
