/-
The Lean project of Strata (tech design 0009).
- `Strata/Model/`: the models, written by hand.
- `Strata/Generated/`: the output of Aeneas (`scripts/translate.sh`). Do not edit.
- `Strata/Proofs/`: the refinement theorems and the theorems of the "Proof obligations" tables.
-/
import Strata.Model.Authorization
import Strata.Model.Document
import Strata.Model.Job
import Strata.Model.Revision
import Strata.Proofs.Authorization
import Strata.Proofs.Document
import Strata.Proofs.Job
import Strata.Proofs.Revision
