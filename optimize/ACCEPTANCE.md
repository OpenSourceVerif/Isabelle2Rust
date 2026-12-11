# Stage 2 验收与论文对照

工作分支为 `rustlight-theories`。验收使用 Isabelle2025、Rust 1.94.0 和分文件导出的 RustLight 前端。下文的编译、结构断言和运行时行为对照分别计数。运行时结论限于列出的语料和输入。

## 验收结果

| 范围 | 验收方法 | 结果 |
| --- | --- | --- |
| 优化器 | `cargo test --all-targets --locked --offline` | 195 项通过。其中 175 项为保留的库测试、2 项为 CLI 测试、18 项直接运行生成 AST 上的新实现。 |
| RustLightAST 根 crate | 同一工具链运行全部目标 | 26 项库测试和 4 项集成测试通过。 |
| 旧 OA 的固定输入 | 对每包分别检查原始源码与新 OA 的输出 | 20/20 包通过。54 个源文件的可打印项均由新 Parser 处理，保留原文的片段数为 0。 |
| Makefile 正常入口 | 在输入副本上执行 `make opt` | IntegratedCopyBorrow_Test 的 5 个输出文件经带锁依赖的 Cargo 构建通过。 |
| 实际 Stage 1 导出 | 在临时目录分别编译本地 6 个导出及优化后的包 | 6/6 通过，包括 HOL Codegenerator、InfixPrecedence、Tuple、Identity Import、IntegratedCopyBorrow 和 IntegratedNestedData。 |
| 归档的 FPP 输入 | 先判定原包能否编译，再验收可编译输入 | add、deq-list、iexec、map 的输入与输出均通过。insort 原包缺少 `BigInt: Linorder`，tree-delete 原包缺少 `BigInt: Candidate::Equal`。这两包单列为输入失败。 |
| 编译器自举 | 优化分文件导出的前端，再分别用优化前、后的前端往返各输入、重印并编译 | 7 包、19 个文件的两套前端输出逐字节相同，各自再次打印也相同。 |

在 28 文件的自举输入中，25 个文件各有至少一个项由生成 Parser 处理。3 个标记模块 `Bytes.rs`、`Rust_Char.rs` 和 `RustLight_Index.rs` 逐字节保留。本轮 PathRef 前端有 724 个解析片段和 144 个原文片段，其中有 126 个函数、14 条 use、1 个 impl 和上述 3 个整文件。例如生成器使用的路径中段泛型 `Option::<Ty>::None` 会让相关函数超出当前 Parser 的覆盖。此前也对分支基线格式的导出做了独立自举，该版为 709 个解析片段和 143 个原文片段。两个数字采用顶层片段口径，包含声明、属性等，不能按优化函数数理解。

### 实际改写

在 20 个固定包的 `src/**/*.rs` 中，按相同方式计数，源码中 `.clone()` 从 **617 处降至 72 处**。全包报告合计选择 133 个借用参数，完成 24 次局部绑定到赋值的改写。静态出现次数不代表运行时间、动态调用次数或分配次数。

| 输入 | 优化前 `.clone()` | 优化后 `.clone()` |
| --- | ---: | ---: |
| integrated_tree | 82 | 3 |
| integrated_list | 68 | 1 |
| mut_chains | 76 | 9 |
| borrow_calls | 30 | 3 |
| last_use | 17 | 5 |

### 反馈驱动的差分测试

每个种子先生成 120 个组合函数并执行。按 LastUse 在每个函数中给出的决定集合选父样本，再追加一个语法结构形成下一代。逐个比较原始包与优化包的输出，包括完整树形、数值和布尔结果、panic 与其消息。每组运行默认配置及 8 个单独关闭优化的配置。出现差异时保留输入、开关与报告，并尝试删除函数来缩小失败集合。[测试实现与语法模板](tests/acceptance.py)

| 种子 | 不同决定集合 | 扩展后的函数 | 每配置的函数与输入组合 | 配置数 | 结果 |
| --- | ---: | ---: | ---: | ---: | --- |
| 7649 | 18 | 138 | 690 | 9 | 全部一致 |
| 20261203 | 16 | 136 | 680 | 9 | 全部一致 |

两轮合计 **12,330 次**生成函数结果比较，另有每个输入都执行的固定探针。组合语料覆盖递归枚举和 Box、构造与解构、元组与数组、索引、遮蔽和赋值、短生命周期借用、提前返回、循环以及 break/continue、带守卫和或模式的 match、局部与逃逸闭包、泛型和跨模块原文调用。固定探针还检查可观察的手写 Clone、部分实例上的 Copy、比较表达式左操作数的借用及块表达式转型。每次差分运行同时要求生成测试函数所在模块的原文片段数为零。

## 论文与实现的三种情况

| 分类 | 对照结论 | 本次处理 |
| --- | --- | --- |
| 1 · 论文条件正确，操作细节未展开 | LastUse 给出 `NoLiveBorrow`，Borrow 给出 `Safe`。实参、比较右侧、索引表达式求值时，接收者或左侧位置仍可能处在借用期。签名改写还需处理包外调用、函数值和前端无法改写的调用者。 | 把求值顺序与保护条件写入 LastUse；为选中的借用实现保留原签名入口。正文是否补充这些边界由作者决定。 |
| 2 · 按正文表述直接应用，有反例 | §5 局部可变更新段落用名字变体和 confinement 识别链。若没有额外的同型前提，`let n=x; let na=(n,true);` 满足先前值之后不再使用，但无法让一个 Rust 局部变量先存整数再存元组。若作者已将同型作为“同一局部状态”的定义前提，这属于前提需要写明。 | 只在确定新旧绑定同型、旧值可覆盖且输出名字不会捕获时改写。待作者决定是否在 Mut 段落写明同型前提。 |
| 3 · 论文正确，实现需要修正 | 旧实现提前预演 LastUse；仅移动调度位置无法保证后续 Borrow 能正确处理已经移动的值。赋值右侧、递归匹配取出的载荷、可重复调用闭包都可能要求拥有值。 | 先运行真正的 LastUse。Borrow 根据新函数体传播参数需求，并同步改写实参和取值。在递归列表查找回归中，借用沿尾部传递，只复制返回的元素。 |

论文目录的当前入口采用 `51supporting`、`52last-use` 和 `53borrow`。本次只记录文字问题，技术修正在实现中完成。[论文第 5 节入口](../../tosem-paper/5.opt.tex) · [Mut](../../tosem-paper/51supporting.tex) · [LastUse](../../tosem-paper/52last-use.tex) · [Borrow](../../tosem-paper/53borrow.tex)

## 验收中暴露并保留的回归

- 自举前端曾把块作为 `as` 的左操作数直接打印，rustc 拒绝该语法。已在 Isabelle 的 Printer 按外部优先级加括号，重新导出并加入可执行探针。
- 只看显式 `&` 会把 `(*f)(sink(f.clone()))` 和 `x == keep(x.clone())` 中的 clone 改成非法移动，触发 `E0505`。LastUse 在求值实参和比较右侧时保护前面建立的隐式借用，索引采用同样的处理。Borrow 也按操作数被隐式借用的规则生成比较，泛型比较直接比较原值，避免分别复制两个操作数。
- 带守卫或相关元组列的匹配，逐列检查会高估穷尽性。现对完整模式行做覆盖检查，守卫可能失败时保留后备分支。
- 泛型实参和引用别名会隐藏引用，局部改名会造成打印后的捕获，原文模块中还可能存在有副作用的手写 Clone。这些情况都有针对新入口的结构断言或执行对照。

## 复现

从工作区根目录执行。依赖已缓存时可使用离线 Cargo。真实导出验收在临时目录复制输入，按本地可用的导出与归档报告结果。

```sh
make -C Isabelle2Rust oa-frontend ISABELLE=/Applications/Isabelle2025.app/bin/isabelle
cargo +1.94.0 test --all-targets --locked --offline --manifest-path Isabelle2Rust/optimize/Cargo.toml
cargo +1.94.0 test --all-targets --locked --offline --manifest-path RustLightAST/Cargo.toml
python3 Isabelle2Rust/optimize/tests/acceptance.py --seed 7649 --cases 120
python3 Isabelle2Rust/optimize/tests/acceptance.py --seed 20261203 --cases 120
python3 Isabelle2Rust/optimize/tests/acceptance.py --local-exports
ISABELLE=/Applications/Isabelle2025.app/bin/isabelle python3 RustLightAST/prototype/check_frontend.py
```

`--work <目录>` 可指定差分测试的保留目录，每个配置均有输出包、可执行探针与逐文件的分析报告。


## 2026-12-04 生成代码的运行时复核

对同一批 Stage 1 输入比较旧 OA（d27f873）和当前实现。sBPF 单步、sBPF 程序和 x64 单步分别完成 6,000、146、6,000 个外部预期检查。七轮配对计时的新／旧中位数分别为 0.697、0.893、0.878。树转换每次分配从 1,016 降到 762，deq2list 的两版均为 900。对外反复读树需要使用公开借用入口，按值保留树时平均多 254 次分配。

新前端补齐泛型枚举路径后，三个主语义模块的函数都能进入 OA。运行库中无条件返回 `*self` 的标准 Clone 提供了额外的 Copy 证据，递归解释器可以共享指令列表。优化器 203 项测试、12,330 次生成式差分及 19 文件的前端自举通过。完整参数、分项审阅、两个独立阶段的对照和原始数据见[工作区实验报告](../../output/oa-precision-20261204/README.md)。
