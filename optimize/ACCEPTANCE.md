# Stage 2 验收与论文对照

## 默认版本

正式构建使用 O1，即维护中的优化器源码与 RustLightAST 根包 R1。独立的 stage1/ 包保留 O0 构建入口。O2 用来验证优化器可以处理自身源码并重新构建。验收关注前端能否重建、接口能否保留、样例输出是否一致。性能记录单独评估。

## 两种调用契约的回归检查

普通 CLI 检查公开按值入口、自定义 Clone、可观察的引用计数和原文边界。项目生成与论文实验以 `--hol-values` 检查自由函数原名改签名、泛型递归重借用和真实调用者。两种契约见 [README](README.md#选择调用契约)。自举使用独立的 `--preserve-api`。

在 optimize 目录运行 `cargo test --locked`，再用 release 版 `cargo-opt` 执行 `python3 tests/recursive_cost.py <binary> <新目录>`。前者覆盖类型别名、跨模块可见性、同名遮蔽和调用适配，后者检查直接递归及局部绑定版本在多种深度上的分配。复查生成质量时应保存逐包 Stage 1 哈希，以同一输入测量编译、诊断、clone、规范化行数和分配。下方历史记录使用旧的入口策略，不能直接视为当前版本的验收结果。

## 论文反例与分配检查

在优化器目录运行以下命令。WORK 指向 runs 下的独立新目录。常规测试使用 tests/gaps 内原始 Stage 1 文件。提供 `--isabelle` 时在独立目录创建会话、重导出并逐字节核对三个理论，再用新导出测试。未提供该选项时脚本明确标记跳过导出。

```sh
cargo fmt --check
cargo test --release --locked --offline --all-targets
cargo clippy --release --locked --offline --all-targets -- -D warnings
cargo build --release --locked --offline
BIN="${CARGO_TARGET_DIR:-target}/release/cargo-opt"
python3 tests/paper_acceptance.py "$BIN" "$WORK/paper" --isabelle
python3 tests/acceptance.py --binary "$BIN" --work "$WORK/differential" --seed 7649 --cases 120
python3 tests/recursive_cost.py "$BIN" "$WORK/recursive"
```

[外部调用者测试](tests/paper_regressions.rs)独立编译库和调用者，覆盖同名 trait、容器副作用、比较、类型证据、辅助函数冲突、泛型传播及闭包寿命。[独立实验](tests/paper_acceptance.py)编译 17 种配置。用计数分配器在输入构造完成后计数，每组重复三次并检查数据结构内容。在完整模式下 one、two 和 twop 应为零次，twice 与 twice2 应各有一个 Rc 分配。逃逸闭包在释放原树后仍能调用。pick 只需复制一个 String。关闭 PreferOwned 时调用者按借用签名适配。

完整论文验收另需指定固定语料和数据集。行数按同一份 91 包输入、统一 rustfmt 与 cloc 统计。静态质量排除二进制自然数 HCT，加入三个 Checked128 应用。强制检查不可达模式时另列 94 包的诊断数。记录各组哈希、编译状态和原始运行样本，分别统计历史导出和现有导出。自举步骤见 [README](README.md#自举)。

## 2026-12-17 分支迁移与自举（历史基线）

在 ZJULab 的 runs/stage2-migrate.ZOtjbbao 复核，使用 Rust 1.94.0 和 Isabelle2025。前端为 RustLightAST/rustlight-theories 07144ef，样例为 RustLightOA cfe14e4。优化器源码见 b718a8a。[自举脚本](../scripts/bootstrap-stage2.py) 使用独立目标目录。

| 检查 | 结果 |
| --- | --- |
| 与 main 对齐的旧管线 | 175 项库测试、4 项其他测试、InfixPrecedence 的 gen 和 opt 通过 |
| O0、O1、O2 | 各 42 项测试通过。28 个包共 111 个文件，原包、无优化和三版优化均可编译，三版 Rust 源码相同 |
| 前端 R0 到 R1 | 563 个片段解析、9 个保留。320 个公开自由函数签名一致。可分析函数中的 clone 调用点 6982 → 5933。112 个成功输入的 AST、符号和打印字节相同，另外 3 个输入均被拒绝 |
| 递归开销 | [分配测试](tests/recursive_cost.py) 记录深度 512 的直接递归从 130816 次堆分配降到 0。先绑定再传递为 0 |
| 固定样例 | 20 个包、54 个文件、原文片段 0。源码中 .clone() 从 617 处降到 135 处 |
| 差分 | 随机种子 7649 和 20261203，各从 120 个函数扩展到 138 和 136 个。原包、无优化、默认及 8 个单项开关的输出对照通过 |
| 手写 Stage 2 | 28 个文件，147 个片段解析、95 个保留。相对于无优化重印，额外改写文件为 0。暂不采用 O2 |

当时默认使用 O0。配对运行 11 轮，样例 7649 上 O0、O1 的优化耗时中位数分别为 197.733 和 198.516 毫秒。700 行输出相同。该样本未显示 O1 的稳定优势。自举重放始终以原始 R0 为输入，不检验反复优化 R1 的幂等性。

## 早期 refactor/stage2 验收

本次在 zjulab 使用 Rust 1.94.0，固定 RustLightAST 5426dea 分文件前端 和 RustLightOA cfe14e4 样例。`948e329` 直接接入该前端有 AST 接口不兼容，性能对照采用已适配接口、尚未拆分模块的 `34a9102`。归档目录为 `runs/refactor-stage2.Kndnj4pt`。

| 检查 | 结果 |
| --- | --- |
| 默认入口 | 独立目录通过 2 项 CLI、26 项原生 AST 和 8 项新增回归。旧库单独通过 175 项测试。 |
| 编译 | 20 个固定包共 54 个文件，原包、无优化往返及优化包均通过 cargo check。两种输出都没有回退到原文。优化前后字面 `.clone()` 计数为 617 和 56。 |
| Stage 1 | 服务器上的 InfixPrecedence 和 Tuple 两包均通过三路检查。InfixPrecedence 另用 `make opt` 生成并构建 3 个源文件。 |
| 运行结果 | [差分脚本](tests/acceptance.py) 在种子 7649 和 20261203 上各生成 120 个函数，往返模式各对比 600 次。反馈扩充后分别为 138、136 个函数，逐一运行默认和 8 种关闭单项优化的配置，每种配置合计 1370 次结果对比，全部一致。标记的 opaque.rs 逐字节保留。 |
| 性能 | [配对脚本](tests/compare_stage2.py) 在种子 7649 的完整输入上预热后交替运行 11 轮。CLI 中位数从 200.060 ms 到 199.758 ms，优化后 Rust 文件相同。无优化模式含第二次解析，为 305.137 ms。四路 release 程序输出的 700 行相同，单次进程运行约 1–2 ms，不能据此推断运行时提速。 |

[新增回归](tests/roundtrip.rs) 包含曾触发 E0382 的短路赋值、模式遮蔽、特化名称冲突、条件链、循环与原文片段。测试范围限于所列输入。优化后的语义保持仍需单独证明。

从 Isabelle2Rust 根目录运行以下命令。当前版本使用相邻的 RustLightAST/rustlight-theories，固定样例需要相邻 RustLightOA，`--local-exports` 使用已有 Stage 1 导出。配对脚本使用独立目标目录构建的两份 release 二进制，最后一个参数应为新目录。

```sh
make oa-frontend
cargo +1.94.0 test --all-targets --locked --offline --manifest-path optimize/Cargo.toml
python3 optimize/tests/acceptance.py --local-exports --work /tmp/stage2-local
python3 optimize/tests/acceptance.py --seed 7649 --cases 120 --work /tmp/stage2-7649
python3 optimize/tests/acceptance.py --seed 20261203 --cases 120 --work /tmp/stage2-20261203
python3 optimize/tests/compare_stage2.py "$BEFORE" "$AFTER" /tmp/stage2-7649 /tmp/stage2-perf
```

## 历史记录

以下结果来自此前的 `rustlight-theories` 分支。验收使用 Isabelle2025、Rust 1.94.0 和分文件导出的 RustLight 前端。下文的编译、结构断言和运行时行为对照分别计数。运行时结论限于列出的语料和输入。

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
