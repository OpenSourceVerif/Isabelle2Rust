# Thingol 到 Rust 的翻译规则

**范围**　Isabelle2Rust Stage 1，基线 [main · 8a0722a91265](https://github.com/OpenSourceVerif/Isabelle2Rust/commit/8a0722a91265fe9e8ba12a80850b773f1e51b565)。以《Isabelle2Rust: Generating Safe Rust from Isabelle/HOL via Ownership-Aware Translation and Optimization》第 4 节的类型、项、声明和代码适配为骨架，细化到能确定 Rust 结构的程度。§1 给出输入和目标语言，§2–§8 决定翻译，§9 决定文件。各节的规则编号供 [spec.md](spec.md) 和测试引用。行号只供核查，指向该提交的旧实现。

阅读例子时，先看一个区别。设 $f:A\to B\to C$，源项都是 $f\ x\ y$。

| 源声明或绑定 | 第一层消费的参数数 | Rust 结果，略去实参的克隆 |
|---|---:|---|
| $f\ x\ y=t$ | 2 | `f(x, y)` |
| $f\ x=\lambda y.t$ | 1 | `(*f(x))(y)` |
| $f$ 是普通的二元函数值 | 2 | `(*f)(x, y)` |
| $f$ 的实例字典将两个箭头分别固定为一元调用（H3） | 1 | `(*(*f)(x))(y)` |

区分这四行需要三项独立信息，即常量的实例化类型、声明的参数边界以及值的 Rust 表示。以下规则分别用 $\tau$、$k$ 和 $s$ 记录它们。

## 1　语言与判断

### G1　源程序

输入是 `Code_Target` 已按目标映射投影的 `Code_Thingol.program`，连同导出符号 $X$、理论上下文和目标配置 $M$。符号以 `Code_Symbol.T` 为准。横线表有序序列，$\epsilon$ 表空列，$u::U$ 表头尾，$\cdot$ 表拼接。$\tau_1\to\cdots\to\tau_n\to\rho$ 右结合。$\mathrm{split}_k(\tau)=(\bar\tau,\rho)$ 只剥去前 $k$ 个箭头，$\mathrm{flat}(\tau)$ 才剥尽右边的箭头。

$$
\begin{aligned}
\tau &::= \alpha\mid \kappa(\bar\tau)\mid \tau\to\tau \\
d &::= \mathrm{Dict}(\overline{C\le D},\,\mathrm{Var}(\alpha,C))
  \mid \mathrm{Dict}(\overline{C\le D},\,\mathrm{Inst}(\kappa,C,\overline{(\tau,\bar d)}))\\
c &= (f,\bar\tau_{\rm inst},\overline{\bar d},\bar\tau_{\rm dom},\rho_{\rm range},a_{\rm opt})\\
t &::= c\mid x\mid \_\mid t\ t\mid\lambda(x:\tau).(t:\rho)
  \mid\mathrm{case}(t:\tau,\overline{p\Rightarrow t},t_{\rm prim})\\
p &::= x\mid\_\mid K\,\bar p\\
q &=(\bar p,t,h,b),\qquad E_f=[q\in E_f^{\rm raw}\mid b=\mathrm{true}]
\end{aligned}
$$

箭头是 `"fun"` 的二元类型应用。常量六项依次对应 `sym, typargs, dicts, dom, range, annotation`。$h$ 是可选定理，$b$ 选择活动方程。模式复用 `iterm`。`IVar NONE` 可作匿名绑定或通配，不能在值位置制造一个有名变量。字典的索引、长度和唯一性标记在以上记法中省略，传递原字典时保留。`ICase.typ` 是被匹配项的类型。

| Thingol 节点 | 需要保存的依据 | 去向 |
|---|---|---|
| `Fun` | 类型方案、活动方程、定理、是否 case 组合子 | F、A、C |
| `Datatype / Datatypecons` | 父类型、参数顺序、各构造器的多态字段 | D、P |
| `Class / Classrel / Classparam` | 载体变量、直接超类、方法声明和所有者 | C |
| `Classinst` | `class, tyco, vs, superinsts, inst_params, superinst_params` | 实例与字典证据。直接方法用 `inst_params` 识别 |
| `NoStmt` 或图外符号 | 先检查映射和声明元数据 | 本身不产生 item，无法解释的活跃引用报错 |

### G2　Rust 目标子集

下列语法描述生成的 Rust 文本。引号标记终结符，`{…}` 表重复，`[…]` 表可选，`Types`、`Exprs` 等复数名表有序逗号列，`Traits` 与 `Bounds` 内用 `+` 分隔各项。空泛型列、空约束、无参 variant 的括号省略。`Name` 是已分配的标识符，`Path` 已选定短名、`crate::` 路径或绝对路径。受注册映射控制的语法以 `ext` 表示，其边界见 M。[code_rust.ML](code_rust.ML) 中的中间表示仅覆盖声明、类型表示与局部调用选择。

```ebnf
Crate    ::= "Cargo.toml" Manifest "src/lib.rs" Modules { File }
File     ::= Generated | RawModule | EmptyModule
Generated::= { Use } { Item }
Use      ::= "use" Path [ "::*" | "as _" ] ";"
Item     ::= "#[derive(Clone)] pub enum" Name G "{" Variants "}"
           | "#[derive(Clone)] pub struct" Name G [ "(" Types ")" ] ";"
           | "pub" Proto Block
           | "pub trait" Name [ ":" Traits ] "{" { Proto ";" } "}"
           | "impl" G Path "for" Ty W "{" { Proto Block } "}"
           | "pub mod" Name "{" Generated "}"
Variant  ::= Name [ "(" Types ")" ]
Proto    ::= "fn" Name G "(" Params ")" "->" Ty W
G        ::= [ "<" Generics ">" ]
Generic  ::= Name [ ":" Bounds ]
W        ::= [ "where" Predicates ]
Predicate::= Ty ":" Bounds
Bound    ::= Path | "'static"
Param    ::= Name ":" Ty
Ty       ::= Name | "Self" | "_" | "!" | Path [ "<" Types ">" ]
           | "(" Types ")" | "Rc<dyn Fn(" Types ") ->" Ty ">" | extTy
Pat      ::= "_" | Name | Bool | "(" Pats ")" | "PhantomData"
           | Path "::" Name [ "(" Pats ")" ] | extPat
Block    ::= "{" { Local } Expr "}"
Local    ::= "let" [ "mut" ] Pat "=" Expr ";" | Proto Block
           | Expr ";" | Name "=" Expr ";" | "while let" Pat "=" Expr "{" { Local } "}"
Args     ::= "(" Exprs ")"
Fish     ::= [ "::<" Types ">" ]
Expr     ::= Name | Literal | "(" Exprs ")" | Block | Expr "as" Ty
           | Path Fish "::" Name [ Args ] | "PhantomData" Fish
           | Path Fish Args | "<" Ty "as" Path ">::" Name Args | Path "::" Name Args
           | "(*" Expr ")" Args | "*" Expr | Expr ".clone()" | Expr "." Name Args
           | "Rc::new(move |" Binders "|" [ "->" Ty ] Block ")"
           | "if" Expr Block "else" Block | "match" Expr "{" { Pat "=>" Expr "," } "}"
           | "panic!" Args | Expr Op Expr | extExpr
Binder   ::= Pat ":" Ty
```

公式中大写名称是 Rust 语法的简记。`BoxNew(e)` 表示 `Box::new(e)`，`Clone(x)` 表示 `x.clone()`。`Call`、`Method`、`Invoke` 分别表示具名调用、关联方法调用和 `(*e)(…)`。`Closure` 表示 `Rc::new(move …)`，`Cast` 表示 `as` 转换。顶层 `Function` 公开，impl 方法与局部函数不加 `pub`。`let mut`、赋值和循环仅供协议代码等受控场合使用。原生映射和手写模块可以超出这套核心语法。

### G3　判断及依赖

$$
\begin{aligned}
\Sigma &= \mathrm{collect}(P,X,M)\\
\Gamma(x)&=(u,\tau,s),\qquad |s|=\tau\\
\Sigma;\Gamma &\vdash t \Uparrow (\tau,s)\\
\Sigma;\Gamma &\vdash t \Downarrow s\leadsto e\\
\Sigma;\Gamma &\vdash p:(\tau,s)\leadsto (\pi,L,\Gamma')\\
\Sigma &\vdash \delta\leadsto \bar I
\end{aligned}
$$

$\Sigma$ 是一次导出的全局事实。$\widehat f$ 表示分配给源符号 $f$ 的目标名，$\bar e_{i:j}$ 表示两端均包含的子列，$i>j$ 时为空。$\Gamma$ 给出局部 Rust 名、HOL 类型和已有表示。上推判断求值的生产者表示，下传判断按消费方期望构造 Rust 项。模式判断同时给出目标模式、进入该臂后的绑定语句和新环境。声明可产生零到多个 item。这些判断可在递归处理 Thingol 项时直接生成 Pretty 文档。换行与缩进不影响判断结果。

局部项的类型恢复只使用已有类型信息。记 $U(t)$ 为在当前环境恢复的 HOL 类型，$\bot$ 为未知。$a\triangleright b$ 优先取已知的 $a$，否则取 $b$。

$$
\begin{aligned}
U(c)&=\bar\tau_{\rm dom}\to\rho_{\rm range},&
U(x)&=\Gamma(x).\mathrm{type},\quad U(\_)=\bot\\
U(t\,u)&=\rho\quad\text{if }U(t)=\tau\to\rho,&
U(\lambda x:\tau.(t:\rho))&=\tau\to\rho\\
U(\mathrm{case})&=U(t_{\rm prim})\triangleright U(t_1)
\end{aligned}
$$

没有首臂时对应项取未知。类型恢复用于选择表示和补参，不承担对 Thingol 重新类型检查的职责。

## 2　表示选择和转换

### H1　默认表示与擦除

$$
\begin{aligned}
s &::= V(\alpha)\mid K_\kappa(\bar s)\mid F([s_1,\ldots,s_k],s_r)\quad(k>0)\\
|V(\alpha)|&=\alpha,\quad |K_\kappa(\bar s)|=\kappa(\overline{|s|})\\
|F(\bar s,r)|&=|s_1|\to\cdots\to|s_k|\to|r|\\
D(\alpha)&=V(\alpha),\quad D(\kappa(\bar\tau))=K_\kappa(\overline{D(\tau)})\quad(\kappa\ne\mathrm{fun})\\
D(\tau)&=F(\overline{D(\tau_i)},D(\rho))
\quad\text{if }\mathrm{flat}(\tau)=(\bar\tau,\rho),\ |\bar\tau|>0
\end{aligned}
$$

$T(V(\alpha))$ 取大写泛型名，trait 自身变量取 `Self`。$T(K_\kappa(\bar s))$ 优先按活动类型映射装入已选的子表示，否则取 $\kappa$ 的 Rust 路径并附类型参数。$T(F(\bar s,r))$ 为 `Rc<dyn Fn(T₁, …, Tₖ) -> R>`，其中 $T_i=T(s_i),\ R=T(r)$。相同擦除允许做表示转换。只有组边界和递归子表示也相同，才能直接复用值。

### H2　类型方案实例化

记 $I_\theta(d,\tau)$ 为用声明模板 $d$ 和实际类型 $\tau$ 恢复布局。先同头同元数匹配，声明变量第一次遇到实际类型 $u$ 时置 $\theta(\alpha)=D(u)$。变量缺省为 $D(\tau)$，相同名义头逐参数递归。若声明有 $n$ 个显式箭头，按**声明**切开实际类型。

$$
\frac{\mathrm{flat}(d)=(\bar d,r)\quad n=|\bar d|>0\quad
      \mathrm{split}_n(\tau)=(\bar u,v)}
 {I_\theta(d,\tau)=F([I_\theta(d_i,u_i)]_{i=1}^{n},I_\theta(r,v))}
$$

例如 $d=A\to\beta$，$\beta:=B\to C$ 时产生 $F([A],F([B],C))$。先代换再整体扁平化会变成 $F([A,B],C)$，把两次调用合在一起。例中基本类型简写为其形状。若模板无法匹配，退回实际类型的默认表示。替换已有形状时只替换原树上的变量一次，保留每个 $F$ 的分组。

反向操作 $\mathrm{bind}(d,s)$ 从消费方得到代换。遇到变量整棵绑定，遇到类型构造器逐位匹配，遇到单个声明箭头就从 $F$ 的首组拆出一个参数，余组作为结果继续。顺序合并时后绑定覆盖同名键。外层只期待最终结果时，沿返回表示的结果链找到同擦除的子树再替换，不能重分途中固定的参数组。

### H3　字典、局部事实和调用点

$$
\begin{aligned}
Q(\tau,\bar d)&=\mathrm{first}([E(d)\mid d\in\bar d,\ |E(d)|=\tau],D(\tau))\\
E(\mathrm{Var}(\alpha,C))&=V(\alpha)\\
E(\mathrm{Inst}(\mathrm{fun},C,[(a,A),(b,B)]))&=F([Q(a,A)],Q(b,B))\\
E(\mathrm{Inst}(\kappa,C,\overline{(u,U)}))&=K_\kappa(\overline{Q(u,U)})\quad(\kappa\ne\mathrm{fun})
\end{aligned}
$$

超类投影链不改载体布局。只有 `typargs` 和 `dicts` 长度相等，且实际类型与证据擦除都吻合时，才采用该证据。函数实例每层只固定一元，缺少深层证据的尾部仍用 $D$。不要把所有多箭头都改成一元链。

| 位置 | 如何求期望 |
|---|---|
| 构造器字段 | 用结果类型参数和同擦除的外层期望实例化多态字段。固定字段保留声明边界 |
| 普通参数 | 声明默认代换 → 外层结果反推 → 对子位置补字典 → 从已绑定变量、lambda 或已知调用返回的非默认容器细化 → 重施匹配的显式字典 |
| 方法参数 | 由类声明和 C2 的接收者形状实例化。多出的参数按方法返回的闭包分组 |
| 映射参数 | 用可恢复的声明模板和外层结果反推。回调实参逐次配对，不能按打印文本找类型 |
| `let`、模式、分支 | 绑定继承生产者表示，模式递归分配字段。每个臂获得同一结果期望 |

这里“非默认容器”指 $K_\kappa(\bar s)\ne D(|K_\kappa(\bar s)|)$，也包括 $F$ 的参数或结果中出现这样的容器。普通参数细化不单凭一个裸函数值的分组改写另一个值的表示。

### H4　返回表示

对于普通函数，令 $\rho=\mathrm{drop}_k(\tau_f)$。在每行的参数环境中上推 RHS，无法确定或擦除不同取 $D(\rho)$。记得到的序列为 $\bar s$。

$$
S_f=\begin{cases}
s&\bar s\ne\epsilon,\ \forall i.\ s_i=s,\quad
  (s\text{ is }K_\kappa\text{ or contains a nondefault container})\\
D(\rho)&\text{otherwise}
\end{cases}
$$

递归回到当前查询栈时返回未知，受该截断影响的查询不入跨调用缓存。上推变量应用时从记录的表示里扣掉已给参数。普通调用用 $S_f$ 作模板代换，方法优先用类声明。若实参少于函数项的形参数量，剩余显式参数形成一组。函数签名和每个 RHS 共用同一结果期望。旧版还单独从实例化的声明尾部算普通直接调用的剩余分组，详见 A2。

### H5　边界转换

设 $B_{s\Rightarrow t}(e)$ 的前提是 $|s|=|t|$。同形时为 $e$。构造新容器时先把期望传给子项。对已经存在的值，在消费边界按以下规则转换。

设展平后的源、目标分别有参数 $\bar a,\bar b$ 和终值 $r,u$。令 $\Lambda_t$ 按目标分组包闭包，$\mathrm{invoke}_s$ 按源分组调用。参数逆向转换，结果正向转换。

$$
B_{s\Rightarrow t}(e)=
\Lambda_t\bar x.\ B_{r\Rightarrow u}
 \bigl(\mathrm{invoke}_s(e,[B_{b_i\Rightarrow a_i}(\mathrm{own}(x_i))]_i)\bigr)
$$

直接的函数适配用限长 lambda 或新鲜参数作 $\eta$ 展开，外层只取目标的第一组，给余体下传目标结果形状。已有容器的转换先取得源值，再用局部函数按构造器重建。对每个字段 $j$，用源、目标参数分别实例化同一字段模板，得 $a_j,b_j$。

$$
y_j=\begin{cases}
\mathrm{BoxNew}(B_{a_j\Rightarrow b_j}(*x_j))&\mathrm{boxed}(K,j)\\
B_{a_j\Rightarrow b_j}(x_j)&\text{otherwise}
\end{cases}
\qquad K(\bar x)\mapsto K(\bar y)
$$

原生积逐分量转换，标记字段按 D3 重建。每次转换按形状对共享辅助函数，先登记函数名再生成其体，避免递归展开。相同类型头沿当前路径再次出现且源形状深度增长、缺少可分解的代数构造器、参数数不一致或擦除改变时拒绝。不能给外部容器臆造构造器。

**核查**　旧实现 L675–1761、L1891–1968、L3343–3529。`Existing_Container_Conversion_Test` 检查列表、集合、嵌套积和递归树的双向转换。`Function_Result_Context_Test` 检查签名与方程体。

## 3　数据声明、构造与解构

设 $\delta=\mathrm{data}\ \kappa(\bar\alpha)=\{K_i(\bar\tau_i)\}_i$。用构造器符号和字段序号索引布局。以下两个固定点各有自己的初值。

### D1　递归字段

令 $N(\tau)$ 收集类型中出现的类型头，包括嵌套实参和函数的定义域与值域。建边 $\kappa\to\lambda$ 当且仅当某字段类型中出现 $\lambda$。无生成声明的头没有出边。基线的 `type_names` 也收集变量名，正常类型变量没有对应的数据声明。

$$
b_{ij}=\left[\exists\lambda\in N(\tau_{ij}).\ \lambda\to^{*}\kappa\right]
\qquad
\mathrm{field}_{ij}=
\begin{cases}
\mathrm{Box}\langle T(D(\tau_{ij}))\rangle&b_{ij}\\
T(D(\tau_{ij}))&\neg b_{ij}
\end{cases}
$$

$\to^*$ 含零步。按**多态声明**计算，包住整个字段。`Cons` 的头字段声明为 $\alpha$，即使在 `List<List<A>>` 中也不能为它另加 `Box`。基线的保守判断可以在 `Rc` 等已有间接层外继续加 `Box`。

### D2　非递归见证

$W_\kappa$ 是在数据中有非递归见证的形参位置集合。初始各表为空，同时迭代到不变。

$$
\begin{aligned}
U_W(\alpha)&=\{\alpha\}\\
U_W(\lambda(\bar t))&=\bigcup_{i\in J} U_W(t_i),
\quad J=\begin{cases}
W_\lambda&\lambda\text{ has a declaration of matching arity}\\
\{1,\ldots,|\bar t|\}&\text{otherwise}
\end{cases}\\
W'_\kappa&=\{j\mid\alpha_j\in\bigcup_{i,l} U_W(\tau_{il})\}\\
H_\kappa&=[\alpha_j\mid j\notin W_\kappa^{*}]
\end{aligned}
$$

$H_\kappa$ 依声明顺序排列。例 $R(A,B)=\mathrm{Empty}\mid\mathrm{More}(B,R(A,B))$，只有 $B$ 得到见证，两个 variant 都追加 `PhantomData<A>`。若 $L(A)$ 只含 $R(A)$，而 $R(A)$ 有直接字段 $A$，下一轮会把见证传播回 $L$。每轮的访问缓存随 $W$ 更新。

### D3　三处共同消费

令 $\theta$ 为 H2 按结果形状得到的参数替换，$e_j$ 已按字段期望翻译。定义 $B_1(e)=\mathrm{BoxNew}(e)$，$B_0(e)=e$。

$$
\begin{aligned}
K_i^{\rm decl}&=K_i(\overline{\mathrm{field}_{ij}},[\mathrm{PhantomData}\langle T(V(a))\rangle]_{a\in H_\kappa})\\
K_i^{\rm expr}&=\widehat\kappa\,G_i\mathbin{::}\widehat K_i
 (\overline{B_{b_{ij}}(e_j)},[\mathrm{PhantomData}\mathbin{::}\langle T(\theta(a))\rangle]_{a\in H_\kappa})\\
K_i^{\rm pat}&=\widehat\kappa\mathbin{::}\widehat K_i
 (\bar\pi,[\mathrm{PhantomData}]_{a\in H_\kappa})
\end{aligned}
$$

- $G_i$ 补足当前 variant 无法推断的类型参数。取 $J_i=\bar\alpha\setminus(\mathrm{FV}(\bar\tau_i)\cup H_\kappa)$。若空，省略。否则按父类型顺序在父路径上写 `::<…>`，$J_i$ 中填具体形状，其余填 `_`。例如 `Option::<A>::None`。
- 表达式只在构造器饱和且无替代映射时加父路径。模式不输出构造时的 `Box::new` 或类型实参。解构按 P2–P3。
- 有构造器的数据声明生成 `#[derive(Clone)] pub enum`。单个零构造器声明生成同样派生的 `pub struct`，无形参用单元式，有形参用逐参数的标记字段。普通单构造器仍保留 enum。

**核查**　L2188–2327、L3724–3772、L4593–4621、L5668–5849。见 `Recursive_Phantom_Test`、`Constructor_Inference_Test`。

## 4　函数声明与递归值

### F1　方程、泛型与边界

设 $\tau_f$ 的右脊长为 $n$，声明变量及 sort 为 $V_f$。去掉 case 组合子、由 impl 独占的投影和不活动方程。在通常的方程组中，每行模式数相同。

$$
k_f=\begin{cases}
n&E_f=\epsilon\quad\text{(call boundary)}\\
1&E_f=[([],t,h,\mathrm{true})],\ n>0,\ \forall(\alpha,S)\in V_f.\ S=\varnothing\\
|\bar p_1|&\text{otherwise}
\end{cases}
$$

第二行先做 $f=t\mapsto f\ z=t\ z$，$z$ 新鲜。只补一个参数，保留余下返回值。带非空 sort 的零模式方程保留零参数。方法按 C2 的逻辑方法元数单独归一化。

令 $(\bar a,\rho)=\mathrm{split}_{k_f}(\tau_f)$。泛型序列 $G_f$ 从整棵声明类型**从右到左**遍历，变量首次遇到时记录，等价于源类型按最后出现位置降序去重。约束由 C3 给出。以 `aux_params` 的逐列首个可用变量或新鲜 `x0` 等分配函数参数，未使用的模式变量先视为通配。

$$
\frac{\forall i.\ \Gamma_i=\mathrm{bindP}(\bar p_i,\overline{D(a)})\quad
      \Sigma;\Gamma_i\vdash t_i\Downarrow S_f\leadsto e_i}
 {\Sigma\vdash f\leadsto
 \mathrm{Function}(\widehat f,G_f,\overline{x:T(D(a))},T(S_f),W_f,
     \mathrm{rows}(\bar x,[(\bar p_i,e_i)]_i))}
$$

值声明和函数声明均输出 `pub fn`。零参值定义和使用分别是 `fn f()` 与 `f()`。单行无须解构时直接使用形参，单行可直接解构时产生 `let`，其余走 P。方程组最外层匹配可消费形参本身。

### F2　没有活动方程

普通单独 `Fun` 的异常分支输出会 `panic!` 的函数，消息是源常量全名。泛型顺序同 F1。保留一项历史差异供对拍。旧 `Exc` 声明用 $n'=n+|\{(\alpha,S)\in V_f\mid S\ne\varnothing\}|$ 从“全部参数后接最终结果”的列表取前缀，余列空时写 `!`，一般无 sort 时正常留下最终结果。普通调用查询仍以 $n$ 为边界。不要由此给普通函数添加运行时字典。遇到两者不一致的输入，单列回归样例核实，不能把它当作普遍成立的类型等式。缺失实例方法走 C4，动态 `Code.abort` 走 M3。

### F3　零参递归值的求值边界

对 F1 归一化后无 sort 的单行零参、非箭头值，单例有自引用或互递归组中被标记的值，检查 RHS 是否会及早触及组内常量。$G$ 为同组函数符号，模式 $m$ 取 $R$（返回位置）、$F$（返回的构造器字段）、$U$（立即消费）。从 $R$ 开始，按下表自上而下判定 $\mathrm{eager}_G(m,t)$。

| 形式 | 判断 |
|---|---|
| $m\in\{R,F\}$，饱和数据构造器 $K\,\bar t$ | 各字段以 $F$ 递归取或 |
| `ICase` | 被匹配项和模式以 $U$ 检查，各臂继承 $m$，忽略备选 primitive |
| $\lambda x.t$ 且 $m=F$ | 假，递归调用留到调用闭包时 |
| 其他 lambda，或一般应用 | 体或左右子项均以 $U$ 检查 |
| 常量，变量 | 常量查是否属于 $G$，变量为假 |

若为真，拒绝并报告 `Rust target does not support self-referential nullary values:`。同一物理节点在三种模式下分别缓存。`K(false, λ_. f())` 可构造一个节点，`K(false, f())` 仍立即递归。`force(K(false, λ_. f()))` 的外层消费者可能立刻调用字段，也必须拒绝。这个局部判据不证明一般余递归的生产性。

**核查**　L1437–1450、L3773–3961、L4156–4211、L4479–4597、L4872–4952。见 `Guarded_Nullary_Value_Test`、`Conditional_Guarded_Value_Test`、`Exception_Generic_Order_Test`。

## 5　变量、闭包与应用

### A1　所有权和抽象

$$
\frac{\Gamma(x)=(u,\tau,s)}
 {\Sigma;\Gamma\vdash x\Downarrow s\leadsto\mathrm{Clone}(u)}
\qquad
\mathrm{own}(e)=
\begin{cases}
u.\mathrm{clone}()&e\text{ reads a bound value }u\\
e& e\text{ already produces an owned result}
\end{cases}
$$

上式针对按值读取。模式绑定、纯变量被调头、已被消费的顶层参数匹配都不再克隆。复合项将按值要求传给子项，无条件在最外层再克隆会改变代价及代码形态。

设 $s=F(\bar a,r)$。将抽象按目标首组取出 $\bar p$，普通完整函数值缺少的右脊参数用新鲜变量补齐。若待补体为 case，把新参数应用分配到各臂，清掉失效的 primitive。安全的模式抽象提升见 P1。令 $Y=(\mathrm{FV}(t)\setminus\mathrm{BV}(\bar p))\cap\mathrm{dom}(\Gamma)$，按自由变量查询的确定顺序枚举。在外层令 $v_y$ 为新鲜捕获名，把每个 $y$ 的局部项重定向到 $v_y$，保留类型及形状，然后引入参数。

$$
\frac{\Gamma'=\mathrm{bindP}(\bar p,\bar a,\Gamma[Y\mapsto\bar v])\quad
      \Sigma;\Gamma'\vdash t\Downarrow r\leadsto e}
 {\Sigma;\Gamma\vdash\lambda\bar p.t\Downarrow s\leadsto
   \mathrm{Cast}(\mathrm{Block}([\mathrm{let}\ v_y=\mathrm{own}(y)]_{y\in Y},
    \mathrm{Closure}(\overline{\pi:T(a)},T(r),e)),T(s))}
$$

子表达式里的完整函数值按上式转为 trait 对象。默认形状且占据整个函数返回体时，返回声明提供强制转换，可以省去 `as` 并把捕获绑定前置。立即调用的 lambda 保留 `Rc::new(move …)`，省去结果注解和外层 `as`。适配器另按 H5 固定分组。嵌套闭包每次创建都要能重新捕获已有值。

### A2　常量头

将 `IConst c` 视为 $c$ 接空参数列。对 `unfold_app` 的 $h\,\bar u$，先分派 M 的特殊协议与注册映射，再处理未映射常量。令 $m=|\bar u|,\ n=|\mathrm{dom}(c)|$。

| 头 | 饱和判据 | 首次调用数 $k$ | 剩余分组 |
|---|---|---:|---|
| 未映射构造器 $K$ | $m=n$ | $n$ | 无，走 D3 |
| 普通函数 $f$ | $m=n$ | $k_f$ | 用字典和已选容器代换实例化声明尾部 |
| 类参数、已收进 impl 的方法 | $m\ge k$ | 方法原声明的箭头数 | 按 C2 的接收者实例化方法结果 |
| 保留为独立函数的投影 | 同普通函数 | $k_f$ | 同普通函数 |
| 注册常量 | M2 | 映射元数 | M2 规定的尾应用 |

不足饱和阈值 $w$ 时，取缺少的声明参数类型并作捕获规避的 $\eta$ 展开。普通、构造器、方法分别取 $n,n,k$。只在少参时用 `saturated_application`。合法的普通 Thingol 常量出现以实例化后的 `dom` 为准。

$$
h\ u_1\ldots u_m\leadsto
\lambda z_{m+1}\ldots z_w.\ h\ u_1\ldots u_m\ z_{m+1}\ldots z_w
$$

达到阈值后，先把实参按 H3 的期望分别翻译为 $\bar e$。设 $\mathrm{groups}(F(\bar a,r))=|\bar a|::\mathrm{groups}(r)$，非函数取空列。

$$
\begin{aligned}
e_0&=\mathrm{Call}(\widehat f,G,\bar e_{1:k})
       \quad\text{or}\quad\mathrm{Method}(T(s_{\rm self}),\widehat C,\widehat g,\bar e_{1:k})\\
J(e,g,\epsilon)&=e\\
J(e,k::g,\bar x\cdot\bar y)&=J(\mathrm{Invoke}(e,\bar x),g,\bar y)\quad (|\bar x|=k)\\
J(e,\epsilon,\bar y)&=\mathrm{Invoke}(e,\bar y)\quad(\bar y\ne\epsilon)\\
\mathcal R[h\,\bar u]&=J(e_0,\mathrm{groups}(s_{\rm ret}),\bar e_{k+1:m})
\end{aligned}
$$

$k=0$ 时仍先生成零参数调用。已知的分组若只给了一部分，先按欠应用规则封装，不能把 `Fn(A,B)` 当成可用一个参数调用的函数。基线的分组循环以 `min` 切片，依赖上游饱和保证。无分组但有实参的最后一式用于旧实现的回退路径。

**显式类型实参**　将普通声明按 $n$ 分成参数列和余型。若余型的自由变量减去参数中的自由变量非空，则用 F1 的整个 $G_f$ 顺序写 `::<…>`。能恢复的槽填上下文细化后的实际 Rust 类型，未知槽填 `_`。否则省略。方法的类型信息放在接收者，构造器用 D3。

### A3　非常量头

变量头从 $\Gamma$ 取已有分组，生成 $J(u,\mathrm{groups}(s),\bar e)$。直接 lambda 的第一组按可展开绑定数，发生额外应用时先调用这组，再调用返回的闭包。其他计算所得的头先以普通所有权规则生成完整表达式，再作解引用调用。给定实参数少于显式元数时，按头的类型补足**剩余全部箭头**，外包闭包。实参期望优先取已知分组的参数形状。`match`、`if` 或绑定块充当被调头时要保留分组括号。

**核查**　L1969–2144、L2263–2632、L3530–3722。见 `Computed_Callee_Ownership_Test`、`Dictionary_Result_Application_Test`、`Composed_Function_Result_Test`。

## 6　case、绑定与有序模式矩阵

### P1　先选择表达方式

`ICase` 同时保存已识别的分支和原始调用。若 `primitive` 的常量头有活动映射，按 M 翻译该调用。否则用分支。求 case 的**结果**类型时先看 `primitive`，失败才尝试首个 RHS，以免在外层环境里查询仅在臂内绑定的变量。

令 $i(p)$ 为不可反驳性，$b(p)$ 表示模式路径跨越至少一个装箱字段，$d(p)$ 表示某个这样的字段内还需检验非变量模式。通配视作匿名变量。

$$
\begin{aligned}
i(x)=i(\_)&=\mathrm{true}\\
i(K\,\bar p)&=[K\text{ is the sole constructor of its declared parent}]
   \land\bigwedge_j i(p_j)\\
\mathrm{direct}(\bar p)&=\bigwedge_j(i(p_j)\land\neg b(p_j))
\end{aligned}
$$

- 空 case 产生 `panic!("empty case")`。有可恢复的结果类型时按 M3 定型。不求值被丢弃的匹配项。
- 单分支时用 `unfold_let` 展开。只有整条链均满足 $\mathrm{direct}$ 才按序产生 `let`。第 $j$ 个 RHS 用引入第 $j$ 个模式**之前**的环境翻译，尾体用全部绑定。原生积映射是否能直接绑定仍取决于基线的单构造器证明。
- 对 $\lambda x.\mathrm{case}\ x\ \mathrm{of}\ p\Rightarrow t$，仅当 $x\in\mathrm{BV}(p)$ 或 $x\notin\mathrm{FV}(t)$ 时，公共查询允许提升为模式抽象。Rust 还要求 $\mathrm{direct}([p])$。失败则保留原形参，在体内匹配。
- 其他情况对有序方程或 case 构造匹配。各行从相同外层映射出发，行内独立绑定，分层匹配共享已占用的目标名集合。未使用变量可变为通配，不能删掉它外层的构造器检验。

### P2　普通和浅层 Box

无装箱路径时，按原序输出臂。多参数方程以元组为匹配项，单参数不增设一元元组。若有装箱但无深层检验，按下式为每个装箱字段产生模式与臂内前缀 $L$。

$$
\begin{aligned}
P_{\rm box}(\_)&=(\_,[])\\
P_{\rm box}(x)&=(z,[\mathrm{let}\ \widehat x=*z])\quad(z\ \mathrm{fresh})\\
\pi_i\Rightarrow e_i&\longmapsto\pi_i\Rightarrow\{L_i\,;\,e_i\}
\end{aligned}
$$

例如 `Suc x` 对应 `Nat::Suc(p0) => { let x = *p0; … }`。所有普通匹配保留最终 `_ => panic!("non-exhaustive match")`。不使用 nightly 的 `box_patterns`。

### P3　深层 Box

用 $M(\bar e,Q,z)$ 表示列、按源序排列的行和失败表达式。行携带剩余模式、局部环境、待执行绑定和 RHS。空行集返回 $z$。列耗尽且有行则执行第一行的绑定和 RHS。第一列全为变量或通配时，给需要变量值的行追加绑定，去掉该列。

其余情形，按第一列构造器首次出现顺序建臂。以下 $\star$ 表示任意变量或通配，$r$ 为余列。$\mathrm{save}$ 在该行需要整个值时保存它，$\bot$ 表示删去该行。

$$
\begin{aligned}
\mathrm{spec}_K(K\,\bar p::r)&=\bar p\cdot r\\
\mathrm{spec}_K(K'\,\bar p::r)&=\bot\quad(K'\ne K)\\
\mathrm{spec}_K(\star::r)&=\mathrm{save}(\star,e_1)\,;\,\_^{\mathrm{arity}(K)}\cdot r\\
\mathrm{def}(\star::r)&=\mathrm{save}(\star,e_1)\,;\,r,\quad
\mathrm{def}(K\,\bar p::r)=\bot
\end{aligned}
$$

$$
\frac{v_j=\begin{cases}*z_j&b_{Kj}\\z_j&\text{otherwise}\end{cases}
\qquad Q_K=\mathrm{filterMap}(\mathrm{spec}_K,Q)}
 {K(\bar z)\Rightarrow M(\bar v\cdot\mathrm{tail}(\bar e),Q_K,z)}
$$

默认臂递归处理 $\mathrm{filterMap}(\mathrm{def},Q)$。两次筛选都保持原序。若通配行使用整个值，进入拆解前保存其克隆。复杂匹配项按需先绑定临时值，避免在分支中重复求值。可以直接命名无须继续判别的字段，也可以消去所有行均不使用的字段。

**反例**　给定三行 `(S (S x), _) → a`、`(y, True) → b y`、`(S z, _) → c z`，输入 `(S Z, True)`。首臂解引用后失败，第二行必须还能拿到整个 `S Z`。若把同为 `S` 的两行提前合在一起且遗漏中间的变量行，就会错误选择第三行。

函数方程可先保留外层元组，把跨 Box 部分作为残余列。代表行向后只可合并表层相同且余列数一致的行，后续行使用的变量须能从残余列取得。跳过互斥表层，全通配默认行可终止扫描。遇到其他重叠、作用域不可恢复或列数不合，退回完整矩阵。深层 case 从单列直接进入矩阵。此优化不能改变首个匹配行。

**核查**　L2820–3333、L3962–4198。见 `Case_Box_Field_Test`、`Residual_Binder_Scope_Test`、`Closure_Pattern_Test`、`Case_Function_Arity_Test`。

## 7　类、实例和约束

### C1　恢复实例身份

设类 $C$ 的自身变量为 $\alpha_C$，直接超类集合为 $P(C)$，方法表为 $L_C$。$\uparrow S$ 表示含自身的超类闭包。类的每个方法在原声明中剥尽右脊，嵌套出现的 $\alpha_C$ 也替换成 `Self`，统一写 `where Self: Sized`。trait 只列直接超类。无方法时额外生成 `impl<T: Super1 + Super2> Marker for T {}`，无超类时为 `impl<T> Marker for T {}`。

$$
\mathrm{id}(f)=
\begin{cases}
(C,\kappa,g)&\mathrm{instOfParam}(f)=(g,\kappa),\ \mathrm{classOfParam}(g)=C\\
(C,\kappa,g)&\text{registration absent},\ (g,f)\in\mathrm{instParams}(C,\kappa)\\
\bot&\text{otherwise}
\end{cases}
$$

查询顺序是 `Axclass.inst_of_param`、`Axclass.class_of_param`，注册缺失时再查 `Classinst.inst_params`。

1. 普通投影候选须有 `Fun`、可识别的类参数及存活的 `Class_Instance(κ,C)`。仅有注册而无所需字典时，保留独立函数。名称后缀不能建立实例身份。
2. 若载体有类型映射，字典中的活跃方法有常量映射且程序中已无该函数节点，按字典补入原生方法。用新鲜形参生成该原生调用。
3. 按 $(C,\kappa)$ 聚合候选，方法槽由 $g$ 标识。首个可用的代表符号承载输出，映射已移去其节点时用字典符号。源载体仍分别保留，直到 C4 验证完成。
4. 已注册为方法的无参构造器若属于相同父类型且满足字典或超类需要，记录为补体来源。其值和模式位置保持构造器身份。例如 `fn zero() -> Self { Int::ZeroInta }`。

### C2　方法签名、接收者与方程

设 $L_C(g)=d$，$k=|\mathrm{flat}(d).\mathrm{args}|$。固定 $k$ **先于**代入载体 $u=\kappa(\bar\beta)$。令 $d'=d[\alpha_C:=u]$，$(\bar a,\rho)=\mathrm{split}_k(d')$。按声明到实例的结构匹配识别 $\alpha_C$，它可藏在 `Itself<Self>`、第二参数或结果中。类参数调用有顶层 `Dict_Var` 时用其变量作分派前缀。否则以已匹配的接收者及 H3 的字典确定表示。登记的 `fun` 实例固定最外一元边界。零元投影可从外层结果期望细化自由的实例参数，最后重新施加字典。

将方法原类型和 $d'$ 对齐，按载体**参数位置**建立变量重命名，贯穿常量的类型实参、嵌套字典、定义域、值域、注解、绑定与 case。令 $l=|\bar p|$，已对齐的行按下式归一化。

$$
N_k(\bar p,t)=
\begin{cases}
(\bar p\cdot\bar z,t\ \bar z)&l<k,\ |\bar z|=k-l,\ \bar z\ \mathrm{fresh}\\
(\bar p,t)&l=k\\
(\bar p_{1:k},\lambda\bar x.t)&l>k,\ \bar p_{k+1:l}=\bar x\\
\mathrm{error}&l>k,\ \text{nonvariable suffix}
\end{cases}
$$

补参避开行内原模式和 RHS 的全部有关名字。多出部分只能是变量或匿名变量，类型从代入后的余箭头取。方法定义不重复声明 impl 泛型。实现体以方法声明确定的结果布局为优先期望。调用产生 `<Receiver as Trait>::method(args)`，基线仅在已有投影但缺少方法所属类时回退到 `Type::method(args)`。例如 `g : α`、$\alpha:=A\to B$ 的方法仍先调用 `g()`，再对结果执行 `(*…)(a)`。

### C3　联合求解函数和 impl 的界

对函数与实例各存 $(V,B)$。$V$ 是按类型参数位置排列的 sort 表，$B$ 是剩余复合谓词集合。$\sqcup$ 对同长参数按位并集，合并 $B$ 前把变量重命名到接收方的参数槽。普通函数初值为声明 sort。投影方法另加入活跃方程的模式和 RHS 所含字典中每个 `Dict_Var` 的 $(\alpha,C)$。同实例方法取并集作为 impl 初值。函数调用边记录常量符号和该次类型实参。

令 $\mathrm{key}(\kappa)$ 为 C4 的载体键。调用实例化 $\sigma$ 将被调声明的形参按位对应到 `typargs`。对 $u:C$ 的需求，按下式分解。

$$
\begin{aligned}
R(\alpha,C)&=(\{\alpha:C\},\varnothing)\\
R(\kappa(\bar u),C)&=
\begin{cases}
\mathrm{need}(I_{C,\mathrm{key}(\kappa)},\bar u)&\text{known impl}\\
\bigsqcup_{D\in P(C)} R(\kappa(\bar u),D)&\text{unmapped marker}\\
(\varnothing,\{\kappa(\bar u):C\})&\mathrm{FV}(\bar u)\ne\varnothing\\
(\varnothing,\varnothing)&\text{otherwise}
\end{cases}\\
\mathrm{need}((V,B),\bar u)&=
 \bigsqcup_{i,\,C\in V_i} R(u_i,C)
 \ \sqcup\ (\varnothing,\{\,\sigma(t):C\mid (t:C)\in B,\ \mathrm{FV}(\sigma(t))\ne\varnothing\,\})
\end{aligned}
$$

已知 impl 只递归到严格较小的类型实参。无类型变量的需求不增添泛型界，具体实现仍须存在。令 $A_f$ 为声明的 sort 表。$\mathrm{extra}(F_f)$ 对普通函数逐位取 $V_i\setminus{\uparrow A_{fi}}$，对投影保留全部 $V_i$，两者都携带 $B$。从初值反复更新，直到所有表均不变。

$$
\begin{aligned}
F'_f &= F_f\sqcup\bigsqcup_{f\to g[\bar u]}\mathrm{need}(\mathrm{extra}(F_g),\bar u)\\
I'_{C,r} &= I_{C,r}
 \sqcup\bigsqcup_{g\in\mathrm{methods}(C,r)} F'_g
 \sqcup\bigsqcup_{D\in\uparrow\{C\}\setminus\{C\}} I_{D,r}
\end{aligned}
$$

只取可查到且元数匹配的表项。旧版在同一强连通分量中传递复合谓词时，若其变量被替为仍含变量的复合类型，立即拒绝，防止出现 $T(A),T(T(A)),\ldots$ 的无穷递增。不能以迭代次数截断并使用不完整的界。

函数泛型和显式 impl 泛型各加 `Clone + 'static`，中间保留所需 trait。函数通常把界放在 `where`，impl 变量界放在头部。复合谓词进入 `where`，并保留 `// @isabelle2rust:compound_where`。若共享 impl 比某个投影 $g$ 自身的超类蕴含或复合谓词更强，保留独立函数供直接调用，impl 内仍有该方法。例如 `fast_mark` 不读取值，`eq_mark` 需要 `Equal`，不能强迫所有直接调用 `fast_mark` 的泛型函数添加 `Equal`。

### C4　合并、补全和归属

映射类型的键取其当前类型语法作用于相应数目的占位参数后的规范拼写，另加标签以区别未映射的源类型头。相同 $(C,\mathrm{key}(\kappa))$ 只是候选合并条件。令 $U(i)$ 是同一全限定名环境下完整 impl 的无布局输出。

$$
\mathrm{coherent}(S)\iff\bigl|\{U(i)\mid i\in S\}\bigr|=1\quad(S\ne\varnothing)
$$

比较含签名、界、所有方法和补体。相同才共用一份 impl，不同报 `cannot merge distinct instances`。例如两个源类型都映射到 `bool`，一个操作返回 $x$，另一个返回 $\neg x$，不得挑第一个。是否合并由实例归属规则决定。比较可复用同一份方法输出逻辑，不依赖源模块的短名或排版宽度。

1. 每个方法按有活动方程的实现、原生实现、已识别零元构造器、缺失补体的顺序填充。缺失者保留声明签名，体为 `panic!("unimplemented instance method: …")`。该兼容策略只容纳导出裁剪留下的空槽。测试若触发它，视为错误。
2. 对已恢复 impl 的每个非空超类，扣除已提供的同键显式或构造器实例，余者补全。令 $D(S,r)$ 为在同一载体上要求超类 $S$ 的显式后代实例。合成实例在位置 $j$ 的界为 $\min_{\le}(\bigcap_{I\in D(S,r)}\uparrow V_{Ij})$，即先展开超类再取交，去掉已被更强界蕴含的约束。无后代可借用时按数据声明形参取空 sort。不能引入无关兄弟实例的额外界。
3. 一般随数据声明放置额外 impl。映射类型及无构造器的抽象声明优先寄于同一规范载体的唯一显式实例代表。保持每键唯一和各声明组的命名空间容量，详见 O1。

**核查**　L1152–1422、L4212–4477、L4621–4675、L5093–5652、L6104–6148。见 `Instance_Registration_Test`、`Instance_Parameter_Order_Test`、`Compound_Call_Bounds_Test`、`Mapped_Instance_Coherence_Test`。

## 8　活动映射、字面量与中止

### M1　投影与声明恢复

设 $H$ 是目标 printings 隐藏的符号集合，$P_0$ 是投影前的图。普通目标入口的可见图和 includes 依据不同。

$$
P=P_0\!\restriction_{\mathrm{Reach}_{P_0-H}(X_0-H)},\qquad
\mathrm{include}(m)\iff D_m=\varnothing\ \lor\quad
   D_m\cap\mathrm{Reach}_{P_0}(X_0)\ne\varnothing
$$

由 `Code_Target` 完成投影及 includes 选择，后端直接接收结果。`exports=[]` 还可表示全部公开，不能据此删除所有节点。被移去的映射符号仍可能出现在子项和字典中。先读存活的 `Fun` 声明，否则对有映射的常量用 `Sign.the_const_type`，数据构造器可由 `Code.get_type` 恢复多态字段和规范结果参数。保留 `TFree` 与带索引 `TVar` 的独立身份。不能索取被投影掉的执行证明。

类型和类也执行各自映射。`fun` 的默认二元语法生成 H1 的扁平函数类型。已决定形状的映射类型参数通过占位槽递归装入各自的 $T(s)$，不能先擦除再取默认布局。

### M2　语法分派

| 条件 | 构造 |
|---|---|
| `Product_Type.Pair` 恰有两参，且不再是程序构造器，类型和常量的活动语法都确认为原生积 | 表达式和模式都写为 `(x, y)`。两个分量分别继承 H2 计算的期望 |
| `HOL.If` 恰有三参，且当前语法确认为原生条件 | `if c { x } else { y }`，条件在条件位置求值，两个分支继承外层期望 |
| `HOL.True / HOL.False` 在模式中有零元 plain 映射 | 保留所注册的字面模式 |
| 其他已映射头，含被重新映射的 Pair 和 If | 下面的注册语法规则 |
| 无映射 | A、D、P 的一般规则 |

基线用带不同槽名的样例调用当前语法并去空白，分别识别 `(First,Second)`、`(first,second)` 和 `ifcond{yes}else{no}`。探测失败表示没有该原生特例，用户中断须传播。仅加载 `Rust_Target` 时允许生成 `Prod::Pair` 和普通 `Bool`。不得只凭 HOL 名称启用快路。

设注册语法消耗 $w$ 个前缀参数，总定义域长度 $n$，已给 $m$ 个。$P_w$ 是按槽位翻译的前缀。

$$
\mathcal R_M(c\,\bar u)=
\begin{cases}
\mathcal R(\eta_n(c\,\bar u))&m<w\ \lor\ w<m<n\\
P_w(\bar u)&m=w\\
\mathrm{Invoke}(P_w(\bar u_{1:w}),\overline{\mathcal R(u_{w+1:m})})&m>w,\ m\ge n
\end{cases}
$$

$w=0$ 可以是返回函数值的表达式。plain 前缀为原标记或具名调用，complex 前缀由回调取得定理、变量环境、fixity 和对应的实参类型。回调按请求顺序消耗相应的参数期望，允许重排、重复或跳过。共享物理节点有多个出现位置时，同节点每次先取首个尚未消费的匹配槽，无匹配则按无期望处理。不要在翻译时强制计算所有子表达式。

### M3　定型和协议

把 $A_s(e)$ 定义为 `identity::<T>(e)`，其中 `T` 是 $T(s)$。这是带完整类型实参的普通调用，路径按 O2 处理。以下三个位置使用它。

1. 空 case 有外部期望或可恢复的类型。
2. 注册语法已消费全部定义域，结果是有类型参数且有类型映射的类型构造器。期望擦除相同则采用该期望，否则取结果默认形状。
3. `String.Code.abort` 的标准动态消息分支。有外部期望则采用，否则按已经供应的参数数目从完整类型扣除相应箭头。

若 `String.literal` 的类型和 abort 常量都已由目标重载，交给注册语法。否则标准协议只消耗消息 $m$ 和延迟实参 $k$。不足二参时只补到二参。饱和后对任意后续实参 $\bar u$ 都成立

$$
\mathcal R_s(\mathrm{abort}\ m\ k\ \bar u)
 = A_s\bigl(\{\,\mathrm{decode}(\mathrm{own}(m))\,;\,
                  \mathrm{panic}(\texttt{"\{\}"},\mathrm{message})\,\}\bigr).
$$

**只计算消息。** 不执行 $k$，不执行 $\bar u$，也不把会 panic 的表达式用作被调头。标准 `String.Literal` 节点须可用且未单独重映射，否则拒绝。按 `while let` 依次取七个位和尾部，字符值为 $\sum_{i=0}^{6}2^i[b_i]$，压入新字符串，尾字段按 D1 决定是否解引用。空尾结束。这一分支允许局部可变状态。基础理论的 abort 回调只作投影注册，意外落入时会报错。

### M4　字面量和配置

- `literals_rust` 的默认数值构造对 $n\ge0$ 取最短大端字节列 $b_1,\ldots,b_k$，满足 $n=\sum_i b_i\,256^{k-i}$，零用 `[0]`。生成 `num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[…])`。负数在正值构造外取负。具体数字配置可改写运算与类型。
- 字符串转义引号和反斜杠。基线把非可打印 ASCII 字节的序号以 `Int.toString` 放入 `\u{…}`，有十进制数字与 Rust 十六进制转义解释不一致的风险。涉及此处时用实测字节判定并单列修复。列表和 cons 的默认回调配置分别是 `enum ";" "[" "]"` 和 `(6,"::")`，不能据此把所有 HOL 列表当作原生数组。
- `Rust_Base_Setup` 选择 bool、布尔运算、条件、积并重定向部分模块。`Rust_BigInt_Setup` 共享 BigInt，`Rust_Source_BigInt_Setup` 给 nat、int、integer 各自的 Rust 类型，`Rust_Source_Integer_BigInt_Setup` 允许独立配置 nat。`Rust_Checked128_Setup` 使用 u128/i128，`Rust_Dashu_Setup` 使用 UBig/IBig。WordU128 等扩展由理论选择。后端不猜测数值配置，也不内置其运算表。

**核查**　`code_target.ML` L399–450，旧后端 L470–485、L1768–1841、L2633–2801、L4730–4756、L5860–5916。见 `Raw_Tuple_If_Test`、`Registered_Result_Test`、`Abort_Protocol_Test`、`Abort_Native_Operand_Test`。

## 9　命名、模块和输出

### O1　声明组和名字

`Code_Namespace.hierarchical_program` 使用 `cyclic_modules=true`、`class_transitive=false`、`class_relation_public=true`。有 `module_name` 时，将所有可达符号的模块前缀固定为请求路径，保留各自的显式或默认基名。空名时沿用 `identifiers`。依据命名空间返回的符号路径引用项目。

$$
\#\mathrm{modify\_stmts}(S)\le |S|\quad\text{for every input group } S
$$

这里计数的是命名空间槽。一个槽可含多个声明。函数或字典领头的组都要保留同组可执行函数和需要的 impl。数据与构造器组收集数据声明，类组从 `Class` 取全部方法和超类。只含附属节点的空组可以不产生输出。禁止为每个缺失超类直接增加一个命名空间槽。

函数和方法名按基线 snake_case 转换，类型、trait 和 variant 取 UpperCamelCase，函数名与类型名分配在各自上下文。局部绑定沿用源名后做 `Name.variant`。类型分配前占用 `Rc, PhantomData, Clone, Sized, Fn, BigInt`、大写泛型名及 marker 的 `T`。同时保留目标注册字、当前 includes 的名字和用得到的无前缀项。所有引用与声明共用分配结果。variant 和方法的后缀只用基名。

基线中 `Rust` 目标注册的完整保留名如下。双引号中的空格属于名字本身。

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

### O2　导入和显示路径

从图依赖收集实际可发射的跨模块项。构造器依赖转父类型，类参数转 trait，已吸收的投影转 trait 和载体，保留的独立函数仍指向函数。排除被映射覆盖的声明和 case 组合子。再加入本模块确实请求的运行时路径，按末段 $b$ 分桶 $P_m(b)$。

$$
\mathrm{short}_m(p)\iff P_m(\mathrm{base}(p))=\{p\}\ \land\quad
 \mathrm{base}(p)\notin \mathrm{ReservedTypes}\cup\mathrm{Local}_m\cup\mathrm{Child}_m
$$

已确定同模块可见的符号直接用局部名。其他候选满足上式时用短名并按路径排序导入，否则保留全路径。`::std::boxed::Box` 安全时走 prelude，不生成 `use`。局部绑定占用 `identity` 时只把受影响的调用改为 `::std::convert::identity`，模块其余位置仍可用短名。`map_runtime_type` 只接受 `crate::` 或 `::` 开头的路径，类型和关联函数走同一解析器。`runtime_type` 在模块范围外返回绝对路径。

### O3　crate

| 文件 | 生成依据 |
|---|---|
| `Cargo.toml` | 默认包名 `isabelle_exported`、版本 `0.1.0`、edition `2024`。`unused`、`nonstandard_style`、`unreachable_patterns` 为 `allow` |
| `src/lib.rs` | 对 includes 名与生成顶层模块名先连接去重，按基线前插折叠的逆序写 `pub mod M;` |
| `src/M.rs` | 顶层模块一个文件，子模块为内联 `pub mod`。原始代码模块独立写出，首行 `// @isabelle2rust:raw_code_module` |
| 空模块 | 预留顶层模块名未产生正文文件时补占位文件，不能与已有文件重名 |

每模块按使用情况加入 `std::rc::Rc`、`std::marker::PhantomData`。含 BigInt 的正文引入 `num_bigint::*` 和 `num_traits::sign::Signed as _`。扫描范围须涵盖映射和原始模块。基线用生成源和原始源中 `num_bigint`、`num_traits`、`dashu_int` 的出现决定依赖。前者要求 `num-bigint = "0.4.6"` 和 `num-traits = "0.2.19"`，仅第二者要求后者。第三者独立增加 `dashu-int = { version = "=0.6.2", default-features = false, features = ["std"] }`。内部非空依赖覆盖值优先，公开 serializer 只接受默认参数。输出为 `Code_Target.Hierarchy` 及 `try (deresolver [])`。

**核查**　L47–72、L4684–4727、L4772–5074、L5936–6080、L6173–6323。见 `Mapped_Type_Import_Test`、`Identity_Import_Test`、`Runtime_Box_Name_Test`。

## 10　规则的精度

上述规则定义成功路径的主要结构与已知拒绝条件。未逐项给出专有数值映射模板、名字冲突时的全部后缀、Pretty 的软换行策略、矩阵中消去列的所有优化以及共享节点的缓存布局。这些细节受 [spec.md](spec.md) 的兼容性约束。F2、M4 所列历史行为属于待核实的兼容边界。这份规则不构成语义保持证明。
