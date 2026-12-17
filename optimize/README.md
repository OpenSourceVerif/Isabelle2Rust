# RustLight Stage 2 所有权优化器

`cargo-opt` 接受一个 Stage 1 导出的 Cargo 库包。包内各源文件共用 Isabelle 导出的符号表，Parser 构造 `RL_Syntax`，优化器在这棵树上改写，Printer 按原模块路径输出。需要直接处理已解析 AST 的调用方可使用 `stage2::optimize_crate`。这个分支依赖相邻的 RustLightAST/rustlight-theories。旧 RustModule 入口在 Isabelle2Rust/main，依赖 RustLightAST/main。两组代码分别检出。[调度实现](src/pipeline/mod.rs) · [验收记录](ACCEPTANCE.md)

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

箭头从提供数据或接口的文件指向使用方。Stage 2 在本仓库，生成的前端在相邻的 RustLightAST/src。

```mermaid
flowchart LR
  subgraph S1["RustLightAST/src"]
    T["ast.rs"] --> A["util.rs"]
    T --> P["parser.rs"]
    T --> Q["printer.rs"]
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

从三个配套仓库的父目录执行，例如 branches/stage2。工具链使用 Rust 1.94.0。前端来自 RustLightAST/rustlight-theories 的根包，重建方式见相邻仓库的 EXPORT.md。示例输入可换成任一 Stage 1 输出包。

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

分析模式列出输入函数的绑定、调用和 clone 决定，不写输出包。优化模式的 `functions` 描述输入，`last_use` 记录 Mut 之后的实际决定。`clones_removed` 统计该遍历删除的 clone；Borrow 后续可能为取得拥有值而引入或移除 clone，报告中的 `clone_audit` 记录可分析函数在各轮前后的静态调用点数，按模块和函数名汇总净增减。一次执行会调用多少次、会分配多少内存，需要另行测量。每个文件另有 `parsed_fragments` 和 `original_fragments`，优化模式还列出保留项的首行。

可独立关闭 `copy`、`mut`、`last-use`、`borrow`、`prefer-owned`、`binding-cleanup`、`closure`、`match-cleanup`，开关形式为 `--disable-名称`。`--keep-unused-copy` 保留未调用的专门化函数。`--disable-closure-cleanup` 仍是 `--disable-closure` 的别名。

适用范围是 Isabelle2Rust 的生成代码。公开泛型的 Clone 可能改变值，普通入口保留这种调用。只有在调用点核实了 Copy 和复制行为的内部特化入口才可额外消除泛型复制。隐式格式读取或泛型名遮蔽会阻止相关函数的改写。生成 Parser 无法接收的顶层项保留原文，带原文标记的整个文件按字节复制。


需要从包外多次查看同一个输入时，使用导出包提供的公开借用入口，例如 `ftree_all_borrowed(&tree)`。原按值入口仍可用，适合调用者已经拥有输入且可以交出所有权的情形。两种入口的测量和真实解释器的验收见[性能复核](ACCEPTANCE.md#2026-12-04-生成代码的运行时复核)。

## 输出排版

`cargo-opt` 写出 Rust 文件时，先用 RustLight Printer 打印，再将连续的已解析片段交给 Rust 1.94.0 的 `rustfmt`。工具链文件已声明 rustfmt 组件。缺少组件时可执行 `rustup component add rustfmt --toolchain 1.94.0`。排版失败时命令报错，在整个包排版成功后才开始写入源码。

- [打印与原文拼接](src/frontend/print.rs) 按原始顺序保留无法解析的片段。标记为原文的整个模块保持字节一致。
- [排版实现](src/frontend/format.rs) 通过 Rust 词法单元定位可换行的位置，为深层嵌套的表达式预留换行。rustfmt 从标准输入读取，使用固定配置，不扫描子模块，不重排导入和模块。
- `--roundtrip` 在格式化之前检查 Printer 输出能否由 Parser 重新读入。最终磁盘源码另做编译和回归检查。`--analysis-only` 跳过排版。
- 库调用 `stage2::emit` 与命令行共用排版路径。内存接口 `stage2::optimize`、`stage2::roundtrip` 和 `stage2::optimize_crate` 保持原行为，无需运行外部工具。
- 自举时沿用 Stage 1 的 `ast.rs`。重新发布前端时使用自举命令，保留这些原始文件并同步更新校验值。

## 自举

正常构建使用相邻 RustLightAST 根包中经过优化的 R1，编译出的优化器称为 O1。自举从 RustLightAST/stage1 中独立保留的 R0 开始，先编译 O0，再由 O0 生成 R1。在 Isabelle2Rust 下运行下面的脚本，目录必须尚未创建。脚本读取相邻 RustLightOA 的固定样例，可重复用 --package 参数加入其他 Stage 1 包。

```sh
python3 scripts/bootstrap-stage2.py /tmp/stage2-bootstrap
python3 optimize/tests/acceptance.py --binary /tmp/stage2-bootstrap/O1/target/release/cargo-opt --seed 7649 --cases 120 --work /tmp/stage2-o1
```

1. O0 用 --preserve-api 处理 R0。这个选项保留已有派生、别名和泛型约束，将新增借用入口限制在包内。脚本沿用原 ast.rs，核对模块出口、原文运行库和公开函数签名，得到 R1。
2. 同一份优化器源码以 R1 为依赖编译成 O1。各轮使用独立 Cargo 目标目录，检查依赖文件和源码哈希。O1 再次优化 R0，结果必须与 R1 相同。
3. O1 处理手写优化器。与只解析再打印的结果相比，记录额外改写。候选 O2 使用完整清单、锁文件和 R1 编译，参与相同的测试。输出保存在指定目录，不覆盖两个仓库的源码。

常规自举逐文件比对 O1/RustLightAST 和正式根包。使用 `make -C optimize bootstrap-from-theories WORK=/tmp/stage2-full` 可先从理论直接导出并核对 R0，再运行相同检查。更新导出时，脚本的 `--from-theories --candidate` 组合在新目录生成两套候选包，发布步骤见相邻 RustLightAST 的 EXPORT.md。

各轮命令、耗时和退出码见 commands.jsonl。verified.json 仅在全部对照通过后生成。clone 数量和计时单独记录，不作为自举通过条件。
