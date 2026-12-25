# OA 的调用流程、数据流与函数入口

旧目录图谱保留作历史对照，当前源码路径见下文。[打开交互图谱](oa-atlas.html) · [查看全景 SVG](oa-atlas.svg) · [单独查看执行顺序](oa-execution.svg)

从「端到端执行顺序」看两个入口在哪里汇合、各阶段何时执行。从「跨文件函数调用」追踪调用者和被调函数，从「跨阶段数据流」追踪 AST、索引、函数体事实和求解结果。每张分图中的节点都附有对应实现的源码节选，并可跳到上游或下游节点。

以下图谱和示例保留重构前的讨论。当前阶段顺序、报告字段和构建方法见 [README](README.md)。绑定决策见 [ownership.rs](src/analysis/ownership.rs)，按绑定身份改名见 [rename.rs](src/transform/rename.rs)，分阶段复制统计见 [report.rs](src/pipeline/report.rs)。

正常导出依次执行 Copy、Mut、LastUse、Borrow 和清理。Borrow 在求解参数位置后检查旧签名使用者。公开 Rust 接口默认受保护，闭合 HOL 导出通过 `--hol-values` 允许原名改签名。[调用契约与例外](README.md#选择调用契约)

## 1. 谁调用谁

下面是默认 CLI 的调用树。缩进表示父函数调用子函数，同一层从上往下是执行顺序。花括号内为源文件。分支用来标明调度者；这些优化在当前实现中依次执行。

```text
main → run                                            {bin/cargo-opt.rs}
├─ write_optimized_sources → stage2::optimize
│  └─ optimize_package                                {pipeline/mod.rs}
│     ├─ split → Parser::parse_module                 可解析项进入 mods
│     ├─ collect_facts / raw_impl_effects             原文提供声明与约束
│     │  raw_copy::collect                            标记模块另提供复制证据
│     ├─ Index::new                                   {analysis/index.rs}
│     ├─ pipeline                                     {pipeline/mod.rs}
│     │  ├─ Resolver::function                        {analysis/resolve.rs}  给局部绑定编号
│     │  ├─ analysis                                  {pipeline/report.rs} 按需生成输入快照
│     │  ├─ copy::apply                               {passes/copy.rs}
│     │  ├─ 对每个函数
│     │  │  ├─ mutation::mutation                     {passes/mutation.rs}
│     │  │  └─ last_use::last_use → Liveness::block   {passes/last_use.rs}
│     │  ├─ borrow::borrow → solve → rewrite        {passes/borrow.rs}
│     │  └─ cleanup::finish                           {passes/cleanup/mod.rs}
│     │     ├─ matches、局部清理、bounds
│     │     ├─ aliases::apply                         {passes/aliases.rs}
│     │     └─ literals::apply（仅闭合 HOL）          {passes/cleanup/literals.rs}
│     └─ 按 layout 拼回原文和 Printer::print_module 的结果
│  写出各 src 文件；按选项写分析报告
└─ write_opt_manifest                                 {bin/cargo-opt.rs}
```

`--roundtrip` 从 [parse](src/frontend/parse.rs) 直接到 [render](src/frontend/print.rs)，输出前重新解析打印片段。普通优化会在两者之间运行分析和改写。

已持有 RustLight AST 的库调用方走另一条入口：`optimize_crate → Index::new → pipeline`。这条入口返回改写后的 crate 和报告。请求报告时，分析结果进入 JSON；后面各 pass 直接查索引、遍历 AST。若显式使用 `--analysis-only`，调度器在输入副本上记录 LastUse 判定并提前返回。

### Copy、LastUse、Borrow 之间传什么

![共享索引的三个消费者、AST 的改写顺序和两处跨函数反馈](oa-flow.svg)

中间这一行由左向右读：**Copy 改过的函数体进入 Mut 和 LastUse，LastUse 改过的函数体进入 Borrow**。上面的索引被三个阶段共同查询，Copy 还会补入确认的类型事实和保留的特化签名。下面的回边分别表示泛型约束传播和借用模式试算，都是求解算法的迭代；每个函数的 LastUse 在正常改写路径上只执行一次。只有自举兼容模式保留匹配预清理。

**源码入口有两条数据流。** 普通可解析项进入 `mods`，运行优化后再打印。带原文标记的模块或未解析项留在 `layout`，输出时按原位置拼回。能识别的声明仍进入索引。对带标记的模块还调用 `raw_copy::collect`，从原文取得无条件、透明复制的证据。知道某个原文函数的签名，并不意味着已经掌握它内部的调用或能改写它。[CLI](src/bin/cargo-opt.rs) · [包处理与调度](src/pipeline/mod.rs) · [原文证据](src/frontend/raw_copy.rs)

### 谁生产数据，谁真正消费它

| 数据 | 生产者 | 消费者和时点 |
|---|---|---|
| `Modules`、共享符号表 | 生成的 Parser 和 `frontend/parse.rs` | 各阶段按顺序读写同一批模块；Printer 用最终符号表打印。 |
| `Index` | `analysis/index.rs::Index::new`，原文证据随后补入 | `Resolver` 和各阶段的 `Context` 查询模块、导入、函数签名、类型及 impl 信息。Copy 更新类型的 Copy 标记，裁剪后把现存函数签名补入索引。 |
| 局部绑定编号 | `resolve.rs::Resolver::function` | 编号留在 AST 上。后续遍历借此区分同名绑定。调用目标则可在需要时由 `Index::function` 查询。 |
| 输入函数的调用、读取的绑定和类型 | `pipeline/report.rs::analysis` | 作为 JSON 的 `functions` 字段返回。Copy 和 Borrow 自行遍历当前 AST 并查索引，不读取这份 JSON。 |
| `BodyFacts` | `analysis/facts.rs::BodyFacts::new` | 按当前函数体建立类型、捕获、受保护绑定和借用关系。Mut 前、LastUse 前会分别建立；Borrow 在 LastUse 后为每个候选函数建立 `BorrowBody`，在试算中复用。 |
| 反向活跃集、逐 clone 的理由 | `passes/last_use.rs::last_use → Liveness::block` | 决定当前 clone 可以复制、移动还是保留。逐点理由进入报告。Borrow 消费已经改写的函数体。 |
| `req`、`edges`、`modes` | Copy 建立前两项，Borrow 建立最后一项 | 各自在本阶段求解或裁剪，目前没有共同用于裁决最终入口数。见下两图。 |

[调度与报告](src/pipeline/mod.rs) · [函数体事实](src/analysis/facts.rs) · [移动判定](src/passes/last_use.rs)

## 2. Copy 怎样产生第二个函数

```mermaid
flowchart TD
  T["字段类型与 impl"] --> K["推导可 Copy 的类型"]
  K -->|更新| I["Index 中的 Copy 事实"]
  O["泛型函数体中的 clone"] --> R["req：函数需要哪些 Copy 约束"]
  I --> R
  C["调用点类型实参"] --> S["将被调方的约束代入调用方"]
  R --> S
  S -->|有新增约束| R
  R -->|收敛| V["为有额外约束的函数建立 f_copy，原 f 仍在"]
  V --> D{"当前实参满足约束？"}
  C --> D
  D -->|满足| Y["调用 f_copy，记录特化边"]
  D -->|不满足或未知| N["继续调用 f"]
  Y --> P["按特化边裁剪不可达的 _copy"]
  P --> U["补入保留的签名，交给后续阶段"]
```

这里有三个不同的决定。能为类型推导 `Copy`，可以直接改类型声明。某个泛型调用满足 `Copy`，可以采用不同实现。是否还需要原泛型函数，要看其余使用者及对外承诺。当前裁剪以**所有非特化函数**为起点，仅针对新生成的 `_copy`；它没有从选定的导出入口反推原函数能否删除。`--keep-unused-copy` 会跳过这次裁剪。[Copy 推导、调用改写与裁剪](src/passes/copy.rs)

## 3. Borrow 怎样决定是否兼容旧签名

```mermaid
flowchart TD
  A["borrow.rs · borrow<br/>读取 Mut、LastUse 后的 AST"] --> B["为模块内自由函数建立 BorrowBody<br/>modes：函数 → 候选参数位置"]
  B --> C["按参数顺序在函数副本上试算 transform<br/>用当前 modes 分析跨函数调用"]
  C --> D{"本轮可接受的位置集合有变化？"}
  D -->|有| C
  D -->|稳定| E{"该函数有选中的借用参数？"}
  E -->|有| J{"需要保留旧签名？"}
  J -->|是| F["保留原名转发入口，另命名借用实现"]
  J -->|否| H
  E -->|无| G["保留原名和签名"]
  F --> H["对真实函数执行 transform<br/>按入口计划改写函数体和调用"]
  G --> H
  H --> I["cleanup::finish → aliases::apply → 打印"]
```

先用 `fixed_signatures` 和原文索引收集不能适配的调用、函数值及常量引用。普通模式还保护公开签名，自举模式保护所有旧签名。其余函数在原名改写。参数之间出现借用与移动重叠时需保留临时值。只有模块级自由函数参与参数模式求解，方法与嵌套函数保留签名并适配其内部直接调用。Copy 的专门化裁剪与 Borrow 的签名选择仍分开执行。[Borrow 求解与入口](src/passes/borrow.rs) · [原文索引](src/analysis/index.rs)

### 决策依据和局部清理

1. `Index::standard_trait` 区分短名、限定路径和导入。正面证据只授予能确认的标准 trait。`Index::fresh` 统一避让符号表及原文中的名字。Copy 将真实路径写入特化表与可达边，Borrow 同时更新发射和递归调用。`forwards` 检查实参顺序、借用和目标形参，避免重复包装。已有同名无关函数不会阻断求解。
2. LastUse 逆向穿过比较或索引右侧时恢复左侧借用集合。Borrow 在最终实参模式下复核重叠。局部试算与最终改写共用成本条件，只有候选形参试算会因全局成本放弃形参。`copy_projection` 将字段读取限制在初始化块。
3. `Match::retain_type` 独立检查类型证据，生成的直接 panic 不提供结果类型。`scoped_calls` 检查共享捕获及调用前缀，生成新绑定后重新解析局部身份。闭包值被保存或返回时保留拥有型数据。
4. `clone_requirements` 在改写后的简单签名和调用上迭代。无法证明安全的目标淘汰依赖它的候选，已知目标的需求按实际类型实参向调用者传播至稳定。再删除无需求的标准约束、内联简单 where 和引入复杂类型别名。

### 历史对照（affe3b61 及之前的双入口设计）

下表统计上一轮三个 checked128 主模块。先排除各自 Stage 1 已有的函数名，再按互斥后缀计数。它衡量生成的源码接口规模，不能用来推断运行时开销或可以删除的总数。

| 主模块 | 仅以 `_borrowed` 结尾 | 仅以 `_copy` 结尾 | 以 `_copy_borrowed` 结尾 |
|---|---:|---:|---:|
| sBPF 单步 | 52 | 7 | 2 |
| sBPF 程序 | 53 | 8 | 2 |
| x64 单步 | 83 | 6 | 3 |

![同一个 sBPF 单步包，关闭与开启 Borrow 后的直接调用边](oa-mapa-calls.svg)

用同一份 checked128 Stage 1 输入，分别运行默认 `cargo-opt` 和 `cargo-opt --disable-borrow` 核对调用边。图中省略了递归自调用、通用 `mapa` 和与转发入口无关的调用。

扫描该输出包全部 Rust 源文件，`mapa_copy` 这个标识符只出现在其定义处。Copy 阶段判定应当保留的调用，在 Borrow 阶段已经改指 `mapa_copy_borrowed`。在只承诺 Stage 1 原有公开接口、且此前生成的辅助名不构成兼容约定的前提下，这个中间入口可以省掉。原有的 `pub fn mapa` 是否能收紧为只接受 Copy，则是另一项接口决定。[上一轮测量与输入版本](../../output/oa-precision-20261204/README.md)

## 4. 历史建议与后续工作

```mermaid
flowchart TD
  A["确定必须保留的公开接口、程序入口和函数值类型"] --> B["登记每个函数的使用位置<br/>直接调用、函数值、原文及包外边界"]
  B --> C["推导类型 Copy 与调用点的泛型约束<br/>候选特化暂存为分析状态"]
  C --> D["恢复 Mut，在候选约束下判断 LastUse<br/>再求 Borrow 模式与所有权成本"]
  D --> E["对每个使用位置验证最终签名<br/>直接传值、加借用或合法适配"]
  E --> F["从必须保留的入口追踪最终调用<br/>递归函数组一同收敛"]
  F --> G{"一个实现能覆盖所需用途和优化？"}
  G -->|能| H["原名只输出一个实现"]
  G -->|不能| I["有旧签名需求就加薄适配<br/>有不同的有效优化才加第二个函数体"]
  H --> J["重写调用、删除无使用的候选，再打印"]
  I --> J
```

| 可验证的条件 | 建议生成的 Rust |
|---|---|
| 函数只观察参数，所有使用处都能适配，原签名可以迁移 | 直接输出原名 `f(&T)`。手里有 `T` 的调用方可以传 `&x`。 |
| 一处确实要求原来的 `fn(T)`，其余调用想借用 | 保留必要的按值适配入口和一个实际函数体。如果所有使用都能安全使用同一个按值实现，也要比较保留单实现的成本。 |
| 所有允许的实例都满足 Copy，且接口允许收紧 | 直接给原名函数增加所需的 Copy 约束。仅在当前包里见过 Copy 实参，不足以收紧开放的公开泛型接口。 |
| Copy 与仅 Clone 的实例共存，但通用体已能高效服务两者 | 保留一个 `f<T: Clone>`。仅仅发现 Copy 调用点，无须产生新名字。 |
| 两类实例都必须支持，Copy 证据又能避免热路径的整链复制 | 保留通用接口和有实际收益的特化实现。逐项检查特化实现是否还需要自己的按值转发入口。 |

**原提案**是在 Borrow 后、打印前增加最终入口检查。当前实现将签名检查放在 Borrow 求解后、生成入口前。以下联合决策仍是后续设想。从外部承诺和原文边界出发追踪真实调用、函数值和递归引用。优先消掉没有使用者的新转发入口。对于闭合且可改签名的函数，将唯一需要的实现改回原名，并同步改写调用、导入和重导出。函数值、原文或包外用途无法证明可改时，保留其约定。随后再把 Copy 和 Borrow 的候选求解前移到同一份计划，避免先生成后删除。单纯把两个 pass 调换顺序无法补齐这些证据。

**验收应同时看源码与运行时。** 报告为每个保留的第二入口列出实际使用位置或对外约定，区分转发入口和第二个函数体。校验闭合调用、公开泛型、函数指针、原文调用以及递归组。复跑上一轮语义差分、三个解释器套件与分配基准，防止入口减少后重新出现深拷贝。

论文的 Copy 段落已经明确允许混合实例分别调用专门化和通用实现；Borrow 段落定义了可借用参数的不动点。建议补充的是“在哪些接口需求下才把候选物化成第二个函数”。现有结果支持细化生成策略，无须据此改写 LastUse 或 Borrow 的核心判定规则。[Copy 段落](../../tosem-paper/51supporting.tex) · [Borrow 段落](../../tosem-paper/53borrow.tex)
