import Sorcery.Resolution

open Sorcery.Resolution

inductive Reply where
  | skipSearch | declineCast | skipCemetery | declineCollection | declineCopy
  deriving DecidableEq

def slot (id seat : Nat) (reply : Reply) : Option (Decision Reply) :=
  if h : seat < 2 then some ⟨id, ⟨seat, h⟩, [reply]⟩ else none

def main : IO Unit := do
  for search in [:3] do
    for cast in [:3] do
      for cemetery in [:3] do
        for collection in [:3] do
          for altar in [:3] do
            for offer in [:3] do
              let mut pending := [slot 0 search .skipSearch, slot 1 cast .declineCast,
                slot 2 cemetery .skipCemetery, slot 3 collection .declineCollection,
                slot 4 altar .declineCopy, slot 5 offer .declineCopy].filterMap id
              let mut line := s!"{search}{cast}{cemetery}{collection}{altar}{offer}"
              for _ in [:pending.length] do
                let some d := pending.head? | throw (IO.userError "missing decision")
                let some reply := d.domain.head? | throw (IO.userError "empty domain")
                let some next := advance pending d.player reply | throw (IO.userError "invalid decline")
                line := line ++ s!" {d.id}{d.player.val}"
                pending := next
              IO.println line
