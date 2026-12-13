use num_bigint::*;
use num_traits::sign::Signed as _;

use ::std::convert::identity;
use crate::Arith::Num;
use crate::Bytes::List;
use crate::Map::map_of;
use crate::RL_Ident::Ident;
use crate::RL_Ident::Member;
use crate::RL_Ident::Mut;
use crate::RL_Ident::PathRef;
use crate::RL_Ops::Bop;
use crate::RL_Ops::Lit;
use crate::RL_Ops::Uop;
use crate::RL_Syntax::Arm;
use crate::RL_Syntax::Blk;
use crate::RL_Syntax::Ekind;
use crate::RL_Syntax::Expr;
use crate::RL_Syntax::MacroStringLiteral;
use crate::RL_Syntax::Pat;
use crate::RL_Types::Ty;
use crate::RustLight::Option;

pub fn operators () -> List<(List<u8>, (Bop, BigInt))> {
    identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"||")), (Bop::OpOr, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
          identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"&&")), (Bop::OpAnd, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"==")), (Bop::OpEq, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                      identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"!=")), (Bop::OpNe, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                            identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"<")), (Bop::OpLt, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                                  identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"<=")), (Bop::OpLe, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b">")), (Bop::OpGt, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
      identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b">=")), (Bop::OpGe, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
            identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"|")), (Bop::OpBitOr, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[5]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                  identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"^")), (Bop::OpBitXor, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[6]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                        identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"&")), (Bop::OpBitAnd, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[7]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                              identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"<<")), (Bop::OpShl, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                                    identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b">>")), (Bop::OpShr, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
  identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"+")), (Bop::OpAdd, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[9]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
        identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"-")), (Bop::OpSub, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[9]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
              identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"*")), (Bop::OpMul, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                    identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"/")), (Bop::OpDiv, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                          identity::<List<(List<u8>, (Bop, BigInt))>>(List::cons((identity::<List<u8>>(List::literal(b"%")), (Bop::OpRem, (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } }))),
                                identity::<List<(List<u8>, (Bop, BigInt))>>(List::nil())))))))))))))))))))))))))))))))))))))
}

pub fn read_operator (s: List<u8>) -> Option<(Bop, BigInt)> {
    map_of(operators(), s.clone())
}

pub fn write_operator (x0: Bop) -> (List<u8>, BigInt) {
    match x0 {
        Bop::OpOr => (identity::<List<u8>>(List::literal(b"||")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[2]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpAnd => (identity::<List<u8>>(List::literal(b"&&")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[3]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpEq => (identity::<List<u8>>(List::literal(b"==")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpNe => (identity::<List<u8>>(List::literal(b"!=")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpLt => (identity::<List<u8>>(List::literal(b"<")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpLe => (identity::<List<u8>>(List::literal(b"<=")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpGt => (identity::<List<u8>>(List::literal(b">")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpGe => (identity::<List<u8>>(List::literal(b">=")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[4]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpBitOr => (identity::<List<u8>>(List::literal(b"|")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[5]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpBitXor => (identity::<List<u8>>(List::literal(b"^")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[6]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpBitAnd => (identity::<List<u8>>(List::literal(b"&")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[7]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpShl => (identity::<List<u8>>(List::literal(b"<<")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpShr => (identity::<List<u8>>(List::literal(b">>")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[8]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpAdd => (identity::<List<u8>>(List::literal(b"+")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[9]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpSub => (identity::<List<u8>>(List::literal(b"-")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[9]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpMul => (identity::<List<u8>>(List::literal(b"*")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpDiv => (identity::<List<u8>>(List::literal(b"/")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        Bop::OpRem => (identity::<List<u8>>(List::literal(b"%")), (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[10]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })),
        _ => panic!("non-exhaustive match")
    }
}

pub fn cast_precedence () -> BigInt {
    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[11]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
}

pub fn block_expression (x0: Expr) -> bool {
    match x0 {
        Expr::Expr (p0, _) => {
            let k = *p0;
            match k.clone() {
                Ekind::ELit (_) => false,
                Ekind::EVar (_) => false,
                Ekind::EPath (_, _) => false,
                Ekind::EAssocPath (_, _, _) => false,
                Ekind::ETuple (_) => false,
                Ekind::EArray (_) => false,
                Ekind::ECtor (_, _, _) => false,
                Ekind::EStruct (_, _, _) => false,
                Ekind::EField (_, _) => false,
                Ekind::EIndex (_, _) => false,
                Ekind::EUnOp (_, _) => false,
                Ekind::EBinOp (_, _, _) => false,
                Ekind::ECast (_, _) => false,
                Ekind::EBorrow (_, _) => false,
                Ekind::ECall (_, _, _) => false,
                Ekind::EMethod (_, _, _, _, _) => false,
                Ekind::ETraitCall (_, _, _, _, _) => false,
                Ekind::EIdentity (_, _, _) => false,
                Ekind::EBoxNew (_, _) => false,
                Ekind::ERcNew (_, _) => false,
                Ekind::EPanic (_) => false,
                Ekind::EClosure (_, _, _, _) => false,
                Ekind::EBlock (_) => true,
                Ekind::EIf (_, _, _) => true,
                Ekind::EIfLet (_, _, _, _) => true,
                Ekind::EIfLetChain (_, _, _) => true,
                Ekind::EMatch (_, _) => true,
                Ekind::ELoop (_) => true,
                Ekind::EWhile (_, _) => true,
                Ekind::EAssign (_, _) => false,
                Ekind::EAssignOp (_, _, _) => false,
                _ => panic!("non-exhaustive match")
            }
        },
        _ => panic!("non-exhaustive match")
    }
}

pub fn unary_precedence () -> BigInt {
    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[12]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
}

pub fn postfix_precedence () -> BigInt {
    (match num_bigint::BigInt::from_bytes_be(num_bigint::Sign::Plus, &[13]).clone() { k => if k <= BigInt::ZERO { BigInt::ZERO } else { k } })
}
