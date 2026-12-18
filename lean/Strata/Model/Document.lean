/-
Model of a document with several revisions (tech design 0078, "The model").
The Lean statements of the "Proof obligations" table of 0078 are about these definitions.
`Strata/Proofs/Document.lean` holds the theorems. Each change of one revision is
`revisionStep` of 0049: this file has no second copy of the rules of one revision.

Revision number `i + 1` of the database is index `i` of the model, so the first revision is 0.
-/
import Strata.Model.Revision

namespace Strata.Model

/-- The revision that a start makes. -/
def newRevision : Revision :=
  { state := .awaitingUpload, retryMark := false, errorClass := none, noText := false }

/-- A document: `count` revisions, each in `revs`, its ready revision (`ready_revision`), and the
revisions that have text parts. -/
structure Document where
  count : Nat
  revs : Nat → Revision
  ready : Option Nat
  texts : List Nat

def Document.empty : Document :=
  { count := 0, revs := fun _ => newRevision, ready := none, texts := [] }

/-- Revision `i`. An index with no revision gives `newRevision`. -/
def Document.rev (d : Document) (i : Nat) : Revision :=
  if i < d.count then d.revs i else newRevision

/-- The five actions of 0078: each is a call of the API or of the worker. -/
inductive DocAction where
  | start
  | finish (i : Nat)
  | finishTooLarge (i : Nat)
  | extracted (i : Nat) (noText : Bool)
  | extractFailed (i : Nat) (c : FailureClass)
  deriving DecidableEq

/-- `revisionStep` with event `e` on revision `i`. An index with no revision changes nothing. -/
def Document.update (d : Document) (i : Nat) (e : RevisionEvent) : Document :=
  if i < d.count then
    { d with revs := fun j => if j = i then revisionStep (d.revs i) e else d.revs j }
  else d

/-- One action. `extracted` follows `end_job`: when the step makes revision `i` ready, `NewerReady`
goes to each older revision, `i` becomes the ready revision, and only `i` keeps text parts. With
`noText`, the worker gives no text part, so no revision has text parts. -/
def step (d : Document) : DocAction → Document
  | .start =>
    { d with count := d.count + 1, revs := fun j => if j = d.count then newRevision else d.revs j }
  | .finish i => d.update i .finish
  | .finishTooLarge i => d.update i .finishTooLarge
  | .extractFailed i c => d.update i (.extractFailed c)
  | .extracted i n =>
    if i < d.count ∧ (revisionStep (d.revs i) (.extracted n)).state = .ready ∧
        (d.revs i).state ≠ .ready then
      { d with
        revs := fun j =>
          if j = i then revisionStep (d.revs i) (.extracted n)
          else if j < i then revisionStep (d.revs j) .newerReady
          else d.revs j
        ready := some i
        texts := if n then [] else [i] }
    else d.update i (.extracted n)

/-- A document that a list of actions makes from the empty document. -/
inductive Reachable : Document → Prop where
  | empty : Reachable Document.empty
  | step {d : Document} (a : DocAction) : Reachable d → Reachable (step d a)

end Strata.Model
