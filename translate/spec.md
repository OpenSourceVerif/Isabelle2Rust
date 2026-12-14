# Rust 后端重构规范

**交付目标**　从 [rule.md](rule.md) 与 [code_rust.ML](code_rust.ML) 的签名实现 Isabelle2025 的 Rust Stage 1。给定同一份 Thingol 输入和目标配置，恢复原有导出接口、可执行行为、错误边界与 Stage 2 所依赖的输出形式。合入前，开发者应能定位每项语义决定发生的阶段。去掉 Thingol 图、所有回调和分析缓存后，仅凭最终 Rust 数据就应能重复输出整个 crate。

基线为 [OpenSourceVerif/Isabelle2Rust · 8a0722a91265fe9e8ba12a80850b773f1e51b565](https://github.com/OpenSourceVerif/Isabelle2Rust/tree/8a0722a91265fe9e8ba12a80850b773f1e51b565)。对应的 `translate/code_rust.ML` blob 是 `40261baa603e8b8b6ede1fd9daf314116d9c1d17`。本次只重建翻译器。现有理论中的注册语法、数值语义、手写源文件、测试和优化器均是调用方或验收依据。

| 需要确定的行为 | 先读 [rule.md](rule.md) | 实现入口 |
|---|---|---|
| 哪些符号还在程序里，应该生成几个 item | G1、M1、O1 | `collect`、`namespaces`、`lower_stmt` |
| 为什么同一箭头类型在这里要分组 | H1–H5、A2–A3 | `selected`、`plan_call`、`adapt` |
| 递归字段如何声明、构造并保持首个匹配 | D1–D3、P1–P3 | `constructor_of`、`lower_pat`、`compile_match` |
| 零参值何时递归，闭包何时捕获 | F1–F3、A1 | `binding_of`、`lower_def`、`lower_lambda` |
| 哪些方法进入 impl，哪些投影单独保留 | C1–C4 | `alias_candidates`、`lower_impl`、`finish` |
| 谁处理原生语法、导入、文件及布局 | M2–M4、O2–O3 | `build`、`finish`、`print_crate` |

## 1　从三个文件开始

1. 在新分支把三份文件置于 `translate/`。若从完整仓库起步，仅替换原后端并增加两份 Markdown。保留 `Rust_Target.thy`、`code_debug_info.ML`、各 setup 理论、`ROOT` 和测试。若从空目录起步，以下探针只需签名文件和 Isabelle 的 `Main`。
2. 当前文件只声明签名，尚无 `Code_Rust` 结构，也没有 `Theory.setup`。先独立检查接口。此时直接 `make code` 会在引用 `Code_Rust` 或目标 `Rust` 的理论处失败。
3. 先用 [Isabelle2025 的 code_ml.ML](https://github.com/seL4/isabelle/blob/5cdba83cd9c7ee47081acb2df0e4a7b7a755cdce/src/Tools/Code/code_ml.ML) 的 OCaml 路径核对声明分组、名称分配和 serializer 装配。可用同目录 `code_scala.ML` 核对模块组织。复用 Isabelle 的公开基础设施。Rust 自己的语义按规则编号实现。旧后端放在独立工作树运行，开发分支不加载它。
4. 优先跑通 §6 第一条完整导出，再逐类扩展。遇到规则没有展开的分支，先记录最小输入、已知输出和约束，再补规则和回归。不要从旧打印函数逐行搬迁。

### 只检查签名及阶段衔接

从包含 `translate/` 的目录执行。临时 session 用 `Main`，不导入旧目标。探针会检查封闭 IR 能否从构造层直接交给打印层。不会尝试实际导出。

```bash
set -eu
probe=$(mktemp -d)
cp translate/code_rust.ML "$probe/"
cat >"$probe/ROOT" <<'ROOT'
session Rust_Interface_Check = Main +
  theories Rust_Interface_Check
ROOT
cat >"$probe/Rust_Interface_Check.thy" <<'THY'
theory Rust_Interface_Check
  imports Main
begin
ML_file "code_rust.ML"
ML \<open>
functor Check_Rust_Composition (S: RUST_SERIALIZER) =
struct
  val render: S.Lower.C.context -> Code_Target.pretty_modules =
    S.Print.print_crate o S.Lower.rust_program_of_program
  val check_def: S.Lower.R.path S.Lower.R.definition -> Pretty.T =
    S.Print.print_def
end
\<close>
end
THY
isabelle build -D "$probe"
```

完成实现后，项目入口仍由 `Rust_Target.thy` 在 `Main` 中依次加载 `code_debug_info.ML` 和 `code_rust.ML`。保留单文件入口也能让 `Diagnostic_Isolation_Test.thy` 在替换诊断模块后重载后端。仅依靠这三份文件可以起草和实现所有核心阶段。正式导出仍依赖 Isabelle，完整数值配置和原测试需要回到基线仓库。

## 2　接口与分层

`CODE_RUST` 是对理论与测试承诺的公开签名。其余签名用于约束内部结构。最终只通过 `structure Code_Rust : CODE_RUST` 暴露八个名字。可在同一文件中用 `local … in … end` 隐藏辅助结构和函子。采用 `code_ml.ML` 的顶层组织习惯，保留 `rust_program_of_program`、`print_rust_stmt`、`print_rust_module`、`serialize_rust`、`serializer_rust` 五个可定位的入口。

| 契约 | 输入 → 输出 | 必须在这里完成 | 不得在这里完成 |
|---|---|---|---|
| `RUST_CONTEXT.collect` | 配置、理论、图、导出符号 → `context` | 事实索引、固定点、名称空间、声明组、方法来源、结果模板 | 创建 Rust 函数体、输出 Rust 源码 |
| `RUST_CONTEXT` 的局部查询 | 不变上下文、词法环境、发生位置 → 表示或调用计划 | 实参和结果形状、接收者、参数分组、绑定与名字 | 构造 Pretty 或回调打印器 |
| `RUST_LOWER.build` | 上下文 → `draft` | 构造类型、模式、表达式、完整 item、语法槽与路径需求 | 留下延迟翻译 RHS 的函数值 |
| `RUST_LOWER.finish` | 上下文、草案 → `R.crate` | 验证别名候选、解析引用、导入、文件、依赖与标记 | 在输出过程中重新分析图或补方法 |
| `RUST_PRINT` | 已解名的目标树 → `Pretty.T` 和 `Hierarchy` | 语法、位置括号、缩进、布局、文件序列化 | 查源节点、决定 trait、类型、所有权、补全、依赖 |
| `RUST_SERIALIZER` | Isabelle 回调 → 文件层次及名字查询 | 接线、注册、处理诊断边界 | 自行重做某条局部规则 |

`RUST_IR` 是目标数据定义。实现一次，由构造器和打印器共享。`RUST_SERIALIZER` 逐一共享生成式 datatype，已有定义的类型别名由这些 datatype 推导。不要在两个结构中各复制一套看似相同的 datatype。建议先实现一份 `Rust_IR : RUST_IR`，再把同一个结构作为参数交给二者。

### 2.1　组合律

以下是实现阶段的接线示意，省略结构限定中不影响阅读的部分。`serializer_rust` 先接收 Isar 参数，`serialize_rust` 再接收理论上下文、配置、投影后的程序和导出符号。保留这两个入口，方便隔离测试。

```sml
fun serialize_rust ctxt config program exports =
  let
    val context = Lower.C.collect ctxt config program exports
    val crate = Lower.rust_program_of_program context
    val files = Print.print_crate crate
  in (files, try (Lower.C.deresolve context [])) end

val serializer_rust : Code_Target.serializer =
  Code_Target.parse_args (Scan.succeed ()) #> K serialize_rust
```

`rust_program_of_program c` 在语义上等于 `finish c (build c)`。名字查询是返回给 Isabelle 的第二个分量，与打印流程分开。`Code_Namespace.print_hierarchical` 可以在构造阶段用作有序折叠，此时它的回调返回 Rust 数据。名称中的 `print` 不规定返回类型。

### 2.2　与 OCaml 后端的对应

| Isabelle2025 参照 | Rust 侧约束 |
|---|---|
| `ml_binding_of_stmt`、`modify_stmts` | 先做源声明分组。保留 `Fun` 与 `Classinst` 混合强连通分量。一个输出槽可含多项声明 |
| `ml_program_of_program` | 建立命名空间和名称查询，随后将源声明真正降为 `R.item` |
| `gen_print_app`、`gen_print_bind` | 借用 fixity、变量工具和语法回调契约。调用元数、克隆和绑定已在构造层决定 |
| `print_ocaml_stmt` | 分解为 `lower_stmt` 和 `print_rust_stmt`。后者的输入只能是 `R.path R.item` |
| `serialize_ml` | 沿用参数和名字查询协议。输出改为包含 Cargo 文件的 `Hierarchy` |

## 3　上下文收集

### 3.1　全局事实

以下顺序给出数据依赖，允许独立查询惰性求值。所有表和缓存限定于一次导出。

1. 保存配置和 `Code_Symbol.Graph.dest` 的稳定遍历顺序。将原始方程和活动方程分开，保留定理供回调。建立构造器、父类型、类方法和成员归属索引。图外映射只恢复声明和当前可用语法，见 G1、M1。
2. 算出每个多态字段的装箱位和每个数据声明的标记参数。`constructor_of` 在声明、构造和模式处返回同一份布局。保留字段顺序和父类型参数顺序，检查向量长度，见 D1–D3。
3. 用注册和字典恢复方法，保留源实例候选。以函数调用边和已知 impl 联合求解约束，判定哪些投影还需独立函数。补超类、选输出宿主、对齐方法签名和方程。保留 `Missing`、`Constructor`、`Native` 与 `Equations` 的区别，见 C1–C4。
4. 应用 F1–F3 的参数边界、异常和零参值检查，建立结果表示查询。类型约束收敛与结果形状的递归截断是两种算法，各自使用独立缓存。构造器和类型图查询不依赖函数的打印结果。
5. 按 O1 调用 `hierarchical_program`。`modify_stmts` 可把多个 `declaration` 放进一个 `group`。在返回给 Isabelle 的 `(export, group)` 中，外部 `export` 与 `group.export` 必须一致。用 `group.host` 回溯原符号，不从临时输出位置猜身份。记录模块的导入候选、本地占名、子模块名及保留名。这里仍不知道某个自定义回调是否实际请求运行时路径。

### 3.2　局部事实

- `scope` 同时保存 `Code_Printer.var_ctxt` 和源变量到 `expected` 的映射。`fresh` 只占名，`bind` 录入源名、目标名、类型和表示。`with_names` 替换名字上下文时保留类型事实。不能用同名覆盖掉外部环境后继续处理下一个兄弟分支。
- `selected` 返回生产者已有表示或未知。`plan_call` 读取当前实参和可选期望，给出 `head, saturation, first, groups, args, result, generics`。其中 `saturation` 是饱和阈值，`first` 是首批 Rust 实参，`groups` 是随后各次 `Invoke` 的组长。注册语法另遵守 M2 的分段条件。`result` 记录本次应用的结果形状，实参期望按位置对齐，泛型未知槽用 `NONE`。
- `expected.hol_type` 必须等于 `erase expected.shape`。默认布局、字典决定的布局、声明继承的边界、外部期望各有各的证据。出现冲突时在消费边界按 H5 转换。禁止修改已有变量的形状来迎合后续使用。
- 全局事实提供可重复查询。局部选择允许依赖行、作用域和形状。不能只用 `sym` 缓存所有出现位置的调用方案。

### 3.3　共享图和公共查询

| 公共入口 | 必须保持的行为 |
|---|---|
| `target` | `"Rust"`，与基础理论的 `code_printing` 注册一致 |
| `runtime_type` | 当前模块内解析绝对运行时类型路径。模块外返回原路径 |
| `map_runtime_type` | 检查绝对路径。注册类型和 `(HOL 常量, Rust 方法名, 元数)` 列表的关联调用 |
| `fold_distinct_iterm_constants` | 作用于常量载荷。应用先左后右，case 先匹配项、再 primitive、再各模式与体。回调须幂等，不能依赖出现次数 |
| `add_distinct_dict_vars` | 递归收集嵌套字典中的变量和类，保持给定累积器的去重及插入顺序 |
| `add_distinct_constsyms` | 遵循 `Code_Thingol.add_constsyms` 的顺序与种子，case 跳过 primitive |
| `add_distinct_varnames` | 与 `Code_Thingol.add_varnames` 结果一致，扣除 lambda 及每个分支的绑定名，跳过 primitive |
| `split_distinct_pat_abs` | 与 `Code_Thingol.split_pat_abs` 等价。可否直接用于 Rust 参数由 P1 另判 |

共享节点可按物理身份去重，前提是查询语义允许。禁止按构造器名或哈希桶直接认定相等。变量查询缓存各子树的自由名摘要，依作用域合并。类型匹配缓存声明与实际节点对，覆盖式代换需按出现位置回放。F3 区分返回、字段、消费三种状态。类型相等、擦除、代换、字典和声明转换都应保留 DAG 共享。诊断字符串和遍历不能先把整张图展开成树。

## 4　目标构造

### 4.1　构造完成的定义

`build` 把每个声明组转换成一列 `R.reference R.item`，保留所属模块和必要的来源索引供诊断。草案中的项已经有完整的签名和函数体。`finish` 将每处 `reference` 解析为 `path` 并产生 `R.crate`。这是目标构造内部的两个步骤。

- `lower_typ` 将 H1 的形状具现为 Rust 类型。泛型顺序、`Self`、形参约束、复合谓词和推断槽均在进入打印前确定。
- `lower_term` 区分已有和期望的表示。`adapt` 仅按 H5 在两种同擦除的表示之间转换，源输入按原表示翻译，防止无限重入。`lower_lambda` 用 `Value / Returned / Immediate` 区分 A1 的三种强制转换环境。`lower_app` 读取计划后，实化首批实参、每一层 `Invoke` 和所有适配器。捕获、克隆、直接调用、限定 trait 调用、变体构造、装箱、强制转换与定型调用均为独立节点。禁止延迟到打印器判断是否加 `()`。
- `lower_pat` 负责可直接表达的模式及浅层解包前缀。`compile_match` 在有序矩阵上处理深层 Box，合并外层失败即回退。首个 `expected option` 是各 RHS 的共同期望，各列另存匹配项的期望，最后一个表达式是失败出口。case 与方程使用同一套判别及行特化算法。每行的条件与正文继承正确的局部环境。
- `lower_impl` 在同一实现头下完成所有 `definition`，包括真实方法、原生转发、构造器补体及必要的缺失方法 panic。旧 IR 的 `Inst(class, tyco, methods)` 只包含方法符号，不能充当最终 Rust item。
- `build` 通过 `alias_candidates` 取得每组原始候选，分别生成完整方法体。`finish` 只比较构造完毕的实现。用统一绝对路径和无软换行的规范 token 序列检查 C4，保留字面量内部空格、方法顺序、泛型、界与映射内容。比较器只读取已构造的数据。先同旧输出交叉验证，再考虑更宽松的等价关系。

**手工检查一个调用。** 若 $f:A\to B\to C$ 只有一个显式参数，给定两个变量 `x,y`，函数项返回一个一元闭包。以下是构造期和输出期的各自责任。形状、路径和失败判断已在进入打印前消解。

```sml
Invoke (Call ((Relative, ["f"]), [], [Clone (Var "x")]),
        [Clone (Var "y")])
```

```rust
(*f(x.clone()))(y.clone())
```

把第一个节点改为 `Call ((Relative, ["f"]), [], [Clone (Var "x"), Clone (Var "y")])` 时，打印器自然产生两参数调用。它没有足够信息自行把前一种树改成后一种树。

### 4.2　封闭的目标表示

`R.crate` 的可达字段只允许目标数据与已决定的文本。不得包含 `iterm`、`itype`、`dict`、`Code_Symbol.T`、`thm`、`Proof.context`、源图、查询闭包、回调、可变表或 `Pretty.T`。输出层也不能经由全局引用、线程局部量或已捕获的私有函数重新获得它们。

| 允许的文本 | 禁止的替代方式 |
|---|---|
| 标识符、单个字面量、运算符、已分段路径 | 用 `Var` 或 `Literal` 保存整段函数、方法调用或任意 Rust 表达式 |
| 来自注册语法的 `MappedTy / MappedPat / MappedExpr` | 把普通结构先渲染成字符串，再装进 `Token` |
| 用户提供的 `RawModule` 原文与 Cargo 配置值 | 用 `RawModule` 绕过自动生成模块的 target IR |
| 另存的源位置及规则编号供诊断 | 把源节点作为打印所需的“注释”挂回目标树 |

在内部构造器检查 `RcFn` 首组非空、字段数和标记数、参数组长度、方法全覆盖、每个 impl 键唯一、局部名字可见、路径已解析、文件名唯一。`Infer` 仅用于允许推断的类型槽。普通读变量、按值捕获与立即被调的变量头要有结构差异。任何规则遗留的 `Missing` 在封闭前都须变成明确的补体或错误。

### 4.3　Isabelle 语法回调的边界

`Code_Printer.const_printer` 和 `tyco_syntax` 本身以 `Pretty.T` 为协议。允许在独立的映射适配代码中处理这种输入，不能以此为由让整个打印器取得 Thingol。建议按以下顺序实现。

1. 上下文收集阶段归类活动映射。原生 tuple、if、布尔模式和 abort 优先走专用规则。类型映射的规范键、原生语法识别可以调用隔离的探针。未通过探针时按用户注册处理。
2. 在需要某个映射的构造点，传入该次定理、变量环境、fixity 和带原类型的实参。为被请求的子项配对位置和期望，构造结构化子树。类型槽必须保留函数分组，模式槽不能继承表达式克隆。
3. 对只组合文档的回调，可用可识别的结构标记代表已建子项和运行时路径，将其结果还原为 `Group / Break / Hardline / Token / Ref / Slot`。子树可被重排或重复。校验标记，禁止全局字符串替换。能否采用此法取决于回调是否观察具体文本。
4. 对读取实参结构或具体渲染内容的回调，在适配层提供真实输入。需要时先收集运行时请求，以冻结的路径表重新调用受影响的映射，并将回调产生的最终片段封闭。此兼容路径必须有来源、测试及作用域，不能吞掉用户异常。未知回调若无法忠实转换，明确暴露不支持的输入并保留为未完成项。
5. `runtime_type` 的解析器仅在适配层动态绑定，离开时恢复，包括异常和中断。若后到的路径使同名短引用失效，统一解析该模块内的所有候选。生成项用路径遍历更新，无需再次翻译方程。原始文本和不透明映射仍需供导入与 Cargo 依赖判断使用。

`reference.spelling` 中 `Exact` 表示按既定路径，`Importable` 参与短名判定，`Qualified` 必须保留限定，`Prelude_Box` 按 O2 特判。`finish` 负责使用所有运行时事实完成导入排序与去重。对结构化代码按目标节点收集需求，原始模块和注册文本允许做基线的兼容性检查。禁止先打印整个 crate，再通过字符串搜索反推控制流、类型或调用方式。

## 5　输出与装配

### 5.1　打印器的可观察契约

`print_typ`、`print_pat`、`print_expr`、`print_def`、`print_rust_stmt`、`print_rust_module` 和 `print_file` 只对目标构造器递归。`print_def` 产生基础函数定义，公开性由所在 item 决定。原始模块单独写出，`print_crate` 保持输入的文件路径和顺序。换行宽度不改变任何路径、依赖、泛型、方法数或表达式结构。

| `position` | `if`、`match` 和绑定块的分组 |
|---|---|
| `Tail` | 函数、分支、闭包的尾部不加多余外括号。可将已决定的顶层绑定顺排 |
| `Delimited` | 参数等已有定界符的位置不再加外括号 |
| `Condition` | 条件和匹配项遵循 Rust 语法，不一律加括号 |
| `Callee` | 复合被调头必须分组，形如 `(*(match … { … }))(x)` |
| `Operand` | 按运算符优先级和结合方向分组。对不透明语法槽，哪怕回调要求 `NOBR` 也要保护块表达式 |

结构块每级缩进四个空格。多行参数和 match 臂以所在 Rust 块为基准，连续的前缀、括号和 `::` 不额外推移缩进。保留既有布局断言以及 `raw_code_module` 和 `compound_where` 两个 Stage 2 标记。用 `Structural_Layout_Test` 与 `check_operand_parentheses.py` 检查这些细节。

### 5.2　目标注册

- 只在最终结构初始化时用 `Theory.setup` 执行一次 `setup`。`Code_Target.add_language` 注册名 `Rust`，参数为 `serializer_rust`、`literals_rust`、`evaluation_args=[]` 和下列 `check`。用 `Code_Target.set_printings` 注册 `Type_Constructor "fun"` 的二元语法，用 `Code_Target.add_reserved` 加入保留名。数值与布尔适配仍由相应理论选择。
- `check.env_var` 为 `ISABELLE_CARGO`，`make_destination=I`。命令在 Isabelle 提供的临时 crate 根执行。不得接受依赖 nightly 的模式或环境覆盖。

```bash
env -u RUSTC_BOOTSTRAP RUSTFLAGS="-Awarnings" "$ISABELLE_CARGO" +1.94.0 build
```

为使新目录不必再读旧后端，以下保留词来自基线的注册集合。每个空格分隔一个名字，双引号中的空格属于名字本身。另加进入 serializer 的 `reserved_syms` 和 O1 的类型占名。

```text
async await dyn gen Self abstract alignof and any as assert become
begin box break case chan class const constraint continue crate default
defer do done downto else end enum exception extern "extern crate" external
fallthrough false final fn for fun func function functor go goto if "if let"
impl import in include inherit initializer interface lazy let loop macro map
match method mod module move mut mutable new object of offsetof open or
override package priv private proc pub pure range rec ref return select self
sig sizeof static struct super switch then to trait true try type typeof unsafe
unsized use val var virtual when where while with yield failwith Z
```

### 5.3　错误与诊断

报错至少能定位到阶段、原始符号和发生位置。保留回归中用于判定的原错误片段，如 `cannot merge distinct instances`、`Rust target does not support self-referential nullary values:`。缺少元数据时区分可用声明恢复、合法空槽与真正不支持三类情况。禁止把任意异常替换成 `panic!` 或空字符串。

诊断由装配层包住收集和构造的相应工作单元。沿用 `AFP_RUST_QUIET=1`、`[Thingol]` 追踪及 `RUST-STMT-CRASH` 报告。对符号和语句按需、限长、至多格式化一次，失败消息复用原摘要。格式化、tracing 或 warning 失败不能阻断成功导出或掩盖原始异常。用能传播中断的 `Exn.result` 等机制，保留取消语义。诊断层可调用 `Code_Debug_Info`，目标打印器不可回查源图。

## 6　实现顺序与最小样例

建议按下列顺序逐步恢复纵向功能。每步从输入到文件跑通，未覆盖的输入明确报出符号与缺失规则。第一步使用下方的独立样例，后续各步引用仓库中的理论名，省去 `_Test.thy`。

| 顺序 | 可观察的交付条件 | 首批样例 |
|---|---|---|
| 1　G、F1、O | 用 Main 中的多态恒等函数跑通类型变量、单行绑定、按值读取、公开函数、模块及 Cargo | 下方 `Rust_Smoke` |
| 2　D、P | 非递归与互递归类型、phantom 固定点、构造、浅解包和有序深匹配共用一张布局表 | `OrdinaryDatatype`、`Recursive_Phantom`、`Case_Box_Field`、`Residual_Binder_Scope` |
| 3　H、A、F | 闭包可反复调用，分组、欠应用、分支、返回表示一致，零参递归有明确接受和拒绝样例 | `HigherOrder`、`Case_Function_Arity`、`Function_Result_Context`、`Guarded_Nullary_Value` |
| 4　C | 类声明、实例来源、超类补全、固定点、重命名及别名冲突可独立核对 | `Method_Eta_Hygiene`、`Instance_Parameter_Order`、`Compound_Call_Bounds`、`Superclass_Closure_Bounds`、`Mapped_Instance_Coherence` |
| 5　H5、M、O | 既有容器转换、映射改变、abort、路径碰撞、依赖和跨模块输出正确 | `Existing_Container_Conversion`、`Registered_Result`、`Raw_Tuple_If`、`Abort_Protocol`、`Identity_Import` |
| 6　兼容和规模 | 诊断隔离、共享图、Stage 2 与库级导出均通过 | `Shared_Name_Queries`、`Signature_Result_Graph`、`Diagnostic_Isolation`、`RBT`、HOL stress |

只有三份文件时，先实现基础结构与注册，再将以下理论放在临时 session 中。若实现引用诊断模块，在完整仓库里改为 `imports Rust_Target` 并去掉 `ML_file`。有 `Code_Rust` 实现之前不运行它。

```isabelle
theory Rust_Smoke
  imports Main
begin
ML_file "code_rust.ML"

definition rust_keep :: "'a \<Rightarrow> 'a" where "rust_keep x = x"

export_code rust_keep in Rust module_name Smoke
end
```

使用 §1 探针的临时目录布局，将理论名和文件名改成 `Rust_Smoke`，`ROOT` 中的 `theories` 改为 `Rust_Smoke`，随后添加 `export_files (in "out") [2] "Rust_Interface_Check.Rust_Smoke:code/**"`，session 名仍为 `Rust_Interface_Check`。运行 `isabelle build -e -D "$probe"`。在 `$probe/out/` 下找到首次导出的 crate（通常为 `export1/`），其中应有 `Cargo.toml`、`src/lib.rs` 和 `src/Smoke.rs`。在未受额外映射影响时，函数应具有以下结构，局部名允许一致改名。

```rust
pub fn rust_keep<A>(x: A) -> A
where
    A: Clone + 'static,
{
    x.clone()
}
```

第一步就对封闭目标树加断言。此例的唯一函数只有一个泛型、一个同型参数、一个同型结果和一个 `Clone (Var …)`。它不需要 `match`、`Rc`、运行时字典或数字依赖。让这棵树在不提供任何源程序的环境里单独通过打印测试。

## 7　对拍与验收

### 7.1　准备基线

使用两份工作树。只在基线工作树执行旧后端。将两个版本的导出根、理论、目标配置、模块名、宽度和外部依赖固定到同一输入。记录仓库提交、Isabelle 版本、AFP 版本及 Rust 工具链。项目使用 Isabelle2025、对应 AFP、Rust 1.94.0 和 Python 3。单理论 Makefile 默认声明 `Word_Lib` 等 AFP 依赖。Stage 2 按仓库说明准备相邻的 RustLightAST。两个工作树的 Isabelle session 名相同，按顺序构建。

以下命令从已实现新后端的仓库根运行，使用新的临时目录保存旧工作树。首次建立时确保本地有该提交。

```bash
set -eu
base=8a0722a91265fe9e8ba12a80850b773f1e51b565
new=$(git rev-parse --show-toplevel)
work=$(mktemp -d)
old="$work/baseline"
git worktree add --detach "$old" "$base"
export ISABELLE_CARGO="$HOME/.cargo/bin/cargo"
unset RUSTC_BOOTSTRAP AFP_RUST_QUIET
isabelle version
cargo +1.94.0 --version
for tree in "$old" "$new"; do
  (
    cd "$tree"
    make code
    make gen DIR=test/regression/functions Name=Guarded_Nullary_Value_Test
    make gen DIR=test/regression/classes Name=Compound_Call_Bounds_Test
    make gen DIR=test/regression/printing Name=Identity_Import_Test
  )
done
```

`make gen` 会重新生成指定理论的 stage1 目录，并对导出的 manifest 逐个执行锁定依赖的 Cargo 构建。把需保留的结果放在生成目录以外。若使用不同的 Cargo 安装路径，令 `ISABELLE_CARGO` 指向可接受 `+1.94.0` 的可执行文件。

### 7.2　单导出样例的运行时对拍

沿用上一段 shell 变量。下面两个理论各有一个导出。把现有 Rust 集成测试复制到对应生成 crate 的 `tests/`，使其中的 `include_str!("../src/…")` 也能正常工作。第三个理论有多个导出并内置了断言，分别运行各 crate。将同一理论的外部测试装到所有导出可能测试了错误的模块，所以对其他多导出理论应按 `module_name` 和测试的 `use` 路径逐项对应。

```bash
set -eu
for tree in "$old" "$new"; do
  (
    cd "$tree"
    for sample in functions/Guarded_Nullary_Value printing/Identity_Import; do
      dir="test/regression/${sample%/*}"
      name=${sample##*/}
      set -- "$dir/stage1/${name}_Test"/*/Cargo.toml
      test "$#" -eq 1 && test -f "$1" || exit 1
      crate=${1%/Cargo.toml}
      mkdir -p "$crate/tests"
      cp "$dir/${name}_Runtime.rs" "$crate/tests/observations.rs"
      cargo +1.94.0 test --locked --manifest-path "$1" --test observations
    done
    for manifest in test/regression/classes/stage1/Compound_Call_Bounds_Test/*/Cargo.toml; do
      test -f "$manifest"
      cargo +1.94.0 test --locked --manifest-path "$manifest"
    done
  )
done
```

生成源也要对照。下例只比较 Cargo 清单和源目录，跳过构建缓存和临时安装的断言。`diff` 返回 1 时保留差异等待分类，其他非零状态视为执行失败。

```bash
set -eu
rel=test/regression/functions/stage1/Guarded_Nullary_Value_Test
set -- "$old/$rel"/*/Cargo.toml
test "$#" -eq 1 && test -f "$1" || exit 1
before=${1%/Cargo.toml}
after="$new/$rel/${before##*/}"
test -f "$after/Cargo.toml"
diff -u "$before/Cargo.toml" "$after/Cargo.toml" >"$work/manifest.diff" || test "$?" -eq 1
diff -ru "$before/src" "$after/src" >"$work/src.diff" || test "$?" -eq 1
wc -l "$work/manifest.diff" "$work/src.diff"
```

两侧都应通过相同断言。`Guarded_Nullary_Value` 枚举长度 0 至 8 的所有布尔词，持续推进 4096 次并重复调用克隆的闭包。`Identity_Import` 同时验证短路径、遮蔽处的绝对路径和实际返回值。`Compound_Call_Bounds` 检查直接投影、跨调用传播及外部复合实例。记录每个 binary 的实际测试数，不能用“0 tests”代替已知断言。

### 7.3　扩大覆盖

```bash
set -eu
make gen DIR=test/unit
make gen DIR=test/regression
make gen DIR=test/fpp
make test DIR=test/example Name=RBT_Test
make hol-stress
```

以上在完整仓库执行，规模测试所需环境同项目说明。基线有 57 个 unit、89 个 regression 的 `*_Test.thy`，计数仅用于发现漏跑。批量目标可能跳过导出计数为零的理论。新增仅含 ML 断言的理论用 `make build TEST_DIR=… TEST_THEORY=…` 单独运行。`make test` 完成两阶段生成和编译，不能代替运行时比较。对括号规则还应在完成 regression 生成后执行以下静态检查。

```bash
set -eu
dir=test/regression/printing
set -- "$dir"/stage1/Conditional_Operand_Test/*/src/Conditional_Operand_Test.rs \
       "$dir"/stage1/Case_Operand_Test/*/src/CaseOperand.rs
test "$#" -eq 2 && test -f "$1" && test -f "$2" || exit 1
python3 "$dir/check_operand_parentheses.py" "$1" "$2"
```

### 7.4　判定差异

| 对比面 | 必查内容 | 拒绝条件 |
|---|---|---|
| 导出与诊断 | 正例、负例、语句定位、取消、超时 | 原可导出变失败，冲突实例被合并，立即递归值被接受，原始异常被诊断替代 |
| 对外契约 | manifest、模块路径、公开名、泛型次序、方法签名、返回形状和 where 界 | 调用方须改源码、额外 trait 限制、导出丢失 |
| 目标结构 | 函数与 `Invoke` 分组、装拆箱位置、捕获、分支顺序、方法体、导入、两个标记 | 仅因能编译便放过求值次序、字典选择或首匹配变化 |
| 运行结果 | 同一输入及种子，比较结构化返回值、有限前缀、回调多次调用和 panic 的消息及触发时点 | 任一可观察结果不同，或把原本未求值的分支提前求值 |
| 输出与规模 | 受测布局、文件清单、构建时间、峰值内存、共享节点访问量 | 已有断言失败、共享图按树爆炸、同输入重复导出漂移 |

对没有现成断言的样例，写一个两边共享的观察函数，按固定顺序打印 `(输入编号, 结果或异常)`，以未混入日志的输出逐行比较。函数值按相同参数序列观察，余递归按相同有限深度观察。先保存原始差异，再区分布局、局部改名与行为差异。允许的局部改名必须保持绑定关系，不能忽略专门检查布局、路径或名称的测试。已知基线问题单独保留最小反例、来源规则、预期和新旧实际结果。两侧相同只能证明这些输入上的一致性。

## 8　每次合并前的检查

- [ ] 新规则有编号，列明输入事实、输出节点和能区分错误实现的样例。普通分支不用逐项抄录旧代码。
- [ ] `RUST_PRINT` 的实现仅依赖目标 IR 和布局设施。在只提供这两项的测试环境中能构造并打印一棵目标树。打印前后查询计数和回调计数的增量均为零。
- [ ] 对同一 `R.crate` 改变宽度并重复打印，路径、方法、泛型和文件集合保持不变。另做一次跨模块重名及局部遮蔽测试。
- [ ] 源节点可追溯到声明、方法与调用方案。最终树不含源查询和未完成方法。新增语法回调有独立兼容样例。
- [ ] 对拍覆盖新增判断的正例、反例与已有调用方，列出未执行项、环境原因和未解释差异。无测试证据时不宣称已恢复该项。
