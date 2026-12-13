use crate::Bytes::List;
use crate::RL_Ident::Attr;
use crate::RL_Ident::Ident;
use crate::RL_Ident::LintSettings;
use crate::RL_Ident::Lt;
use crate::RL_Ident::Member;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::Vis;
use crate::RL_Ops::Bop;
use crate::RL_Ops::Lit;
use crate::RL_Ops::RangeK;
use crate::RL_Ops::Uop;
use crate::RL_Types::Ty;
use crate::RustLight::Option;

#[derive(Clone)]
pub enum MacroStringLiteral {
    MacroStringLiteral (List<u8>, List<u8>)
}

#[derive(Clone)]
pub enum Pat {
    PWild,
    PRawIdent (u64),
    PVar (Mut, Ident),
    PAt (Mut, Ident, Box<Pat>),
    PLit (Lit),
    PRef (Mut, Box<Pat>),
    PTuple (Box<List<Pat>>),
    PCtor (PathRef, Box<Option<List<Pat>>>),
    PAssocUnit (PathRef, List<Ty>, u64),
    PStruct (PathRef, Box<List<(u64, Pat)>>, bool),
    POr (Box<List<Pat>>),
    PRange (Option<Lit>, RangeK, Option<Lit>)
}

#[derive(Clone)]
pub enum Bound {
    BTrait (List<u64>, List<Ty>),
    BLifetime (Lt)
}

#[derive(Clone)]
pub enum Gparam {
    GPType (u64, List<Bound>),
    GPLifetime (Lt)
}

#[derive(Clone)]
pub enum Wpred {
    WType (Ty, List<Bound>),
    WLifetime (Lt, List<Lt>)
}

#[derive(Clone)]
pub enum FnSig {
    FnSig (u64, List<Gparam>, List<(Pat, Ty)>, Option<Ty>, List<Wpred>)
}

#[derive(Clone)]
pub enum Arm {
    Arm (Pat, Box<Option<Expr>>, Box<Expr>)
}
#[derive(Clone)]
pub enum Ekind {
    ELit (Lit),
    EVar (Ident),
    EPath (PathRef, List<Ty>),
    EAssocPath (PathRef, List<Ty>, u64),
    ETuple (Box<List<Expr>>),
    EArray (Box<List<Expr>>),
    ECtor (PathRef, List<Ty>, Box<List<Expr>>),
    EStruct (PathRef, List<Ty>, Box<List<(u64, Expr)>>),
    EField (Box<Expr>, Member),
    EIndex (Box<Expr>, Box<Expr>),
    EUnOp (Uop, Box<Expr>),
    EBinOp (Bop, Box<Expr>, Box<Expr>),
    ECast (Box<Expr>, Ty),
    EBorrow (Mut, Box<Expr>),
    ECall (Box<Expr>, List<Ty>, Box<List<Expr>>),
    EMethod (Box<Expr>, u64, List<Ty>, Box<List<Expr>>, Option<List<u64>>),
    ETraitCall (List<u64>, Ty, u64, List<Ty>, Box<List<Expr>>),
    EIdentity (List<u64>, List<Ty>, Box<Expr>),
    EBoxNew (Option<List<u64>>, Box<Expr>),
    ERcNew (Option<List<u64>>, Box<Expr>),
    EPanic (Option<MacroStringLiteral>),
    EClosure (bool, List<(Pat, Option<Ty>)>, Option<Ty>, Box<Expr>),
    EBlock (Box<Blk>),
    EIf (Box<Expr>, Box<Blk>, Box<Option<Expr>>),
    EIfLet (Pat, Box<Expr>, Box<Blk>, Box<Option<Expr>>),
    EIfLetChain (Box<List<(Option<Pat>, Expr)>>, Box<Blk>, Box<Option<Expr>>),
    EMatch (Box<Expr>, Box<List<Arm>>),
    ELoop (Box<Blk>),
    EWhile (Box<Expr>, Box<Blk>),
    EAssign (Box<Expr>, Box<Expr>),
    EAssignOp (Bop, Box<Expr>, Box<Expr>)
}
#[derive(Clone)]
pub enum Expr {
    Expr (Box<Ekind>, Option<Ty>)
}
#[derive(Clone)]
pub enum Stmt {
    SLet (Pat, Option<Ty>, Box<Option<Expr>>),
    SExpr (Box<Expr>, bool),
    SReturn (Box<Option<Expr>>),
    SBreak,
    SContinue,
    SLocalFn (Box<FnDecl>)
}
#[derive(Clone)]
pub enum Blk {
    Body (Box<List<Stmt>>, Box<Option<Expr>>)
}
#[derive(Clone)]
pub enum FnDecl {
    FnDecl (List<Attr>, Vis, FnSig, Box<Blk>)
}

#[derive(Clone)]
pub enum UseTree {
    UName (u64),
    URename (u64, u64),
    UGlob,
    UPath (u64, Box<UseTree>),
    UGroup (Box<List<UseTree>>)
}

#[derive(Clone)]
pub enum Fields {
    FUnit,
    FTuple (List<(Vis, Ty)>),
    FNamed (List<(Vis, (u64, Ty))>)
}

#[derive(Clone)]
pub enum Item {
    IFn (FnDecl),
    IStruct (List<Attr>, Vis, u64, List<Gparam>, List<Wpred>, Fields),
    IEnum (List<Attr>, Vis, u64, List<Gparam>, List<Wpred>, List<(u64, Fields)>),
    ITrait (List<Attr>, Vis, List<u64>, List<Gparam>, List<Bound>, List<Wpred>, List<FnSig>),
    IImpl (List<Attr>, List<Gparam>, Option<List<u64>>, Ty, List<Wpred>, List<FnDecl>),
    IAlias (Vis, u64, List<Gparam>, List<Wpred>, Ty),
    IConst (Vis, u64, Ty, Expr),
    IUse (Vis, UseTree),
    IMod (Vis, u64, Box<Option<List<Item>>>),
    IAttributed (List<Attr>, Box<Item>),
    IModuleLints (List<LintSettings>, Box<List<Item>>)
}

#[derive(Clone)]
pub enum Module {
    Module (List<u64>, List<Item>)
}

#[derive(Clone)]
pub enum Crate {
    Crate (Symtab, List<Module>)
}

pub fn macro_literal_spelling (x0: MacroStringLiteral) -> List<u8> {
    let MacroStringLiteral::MacroStringLiteral (x1, _) = x0;
    x1.clone()
}
