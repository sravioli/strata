/-
The theorems of the "Proof obligations" table of tech design 0078, on the model of a document
(`Strata/Model/Document.lean`). Each theorem has its table name in the namespace `Strata`.
The model gives revision number `i + 1` of the database the index `i`.

The proofs use one invariant of a reachable document, `Inv`. Each action keeps it, and the facts
of one step of a revision come from `revisionStep` of 0049.
-/
import Strata.Model.Document

namespace Strata

open Model

/-! ## Facts of one step of a revision -/

/-- The events that a document gives to one revision with `Document.update`. -/
def Plain : RevisionEvent → Prop
  | .finish | .finishTooLarge | .extractFailed _ => True
  | _ => False

theorem plain_ready (r : Revision) (e : RevisionEvent) (h : Plain e) :
    (revisionStep r e).state = .ready ↔ r.state = .ready := by
  obtain ⟨s, m, c, t⟩ := r
  cases e <;> simp [Plain] at h <;> cases s <;> simp [revisionStep] <;> split <;> simp

theorem plain_superseded (r : Revision) (e : RevisionEvent) (h : Plain e) :
    (revisionStep r e).state = .superseded ↔ r.state = .superseded := by
  obtain ⟨s, m, c, t⟩ := r
  cases e <;> simp [Plain] at h <;> cases s <;> simp [revisionStep] <;> split <;> simp

theorem newer_ready_final (r : Revision) :
    (revisionStep r .newerReady).state = .failed ∨
      (revisionStep r .newerReady).state = .superseded := by
  obtain ⟨s, m, c, t⟩ := r
  cases s <;> simp [revisionStep]

theorem newer_ready_not_ready (r : Revision) : (revisionStep r .newerReady).state ≠ .ready := by
  obtain ⟨s, m, c, t⟩ := r
  cases s <;> simp [revisionStep]

/-- A step to `ready` from another state starts from `uploaded`. -/
theorem extracted_from_uploaded (r : Revision) (n : Bool)
    (h : (revisionStep r (.extracted n)).state = .ready) (h' : r.state ≠ .ready) :
    r.state = .uploaded := by
  obtain ⟨s, m, c, t⟩ := r
  cases s <;> simp_all [revisionStep]

/-- An `extracted` that does not make a new ready revision leaves the revision as it is. -/
theorem extracted_same (r : Revision) (n : Bool)
    (h : ¬((revisionStep r (.extracted n)).state = .ready ∧ r.state ≠ .ready)) :
    revisionStep r (.extracted n) = r := by
  obtain ⟨s, m, c, t⟩ := r
  cases s <;> simp_all [revisionStep]

theorem final_stays (r : Revision) (e : RevisionEvent) (h : r.state = .failed) :
    revisionStep r e = r :=
  Model.final_sticky r e (Or.inl h)

theorem new_revision_state : newRevision.state = .awaitingUpload := rfl

/-! ## The invariant of a reachable document -/

structure Inv (d : Document) : Prop where
  ready_in : ∀ i, d.ready = some i → i < d.count ∧ (d.revs i).state = .ready
  ready_is : ∀ j, j < d.count → (d.revs j).state = .ready → d.ready = some j
  older : ∀ i j, d.ready = some i → j < i →
    (d.revs j).state = .failed ∨ (d.revs j).state = .superseded
  newer : ∀ j, j < d.count → (d.revs j).state = .superseded → ∃ k, d.ready = some k ∧ j < k
  texts : ∀ j, j ∈ d.texts → d.ready = some j

theorem inv_empty : Inv Document.empty where
  ready_in := by simp [Document.empty]
  ready_is := by simp [Document.empty]
  older := by simp [Document.empty]
  newer := by simp [Document.empty]
  texts := by simp [Document.empty]

theorem update_fields (d : Document) (i : Nat) (e : RevisionEvent) :
    (d.update i e).count = d.count ∧ (d.update i e).ready = d.ready ∧
      (d.update i e).texts = d.texts := by
  unfold Document.update; split <;> simp

theorem update_revs (d : Document) (i j : Nat) (e : RevisionEvent) :
    (d.update i e).revs j = if i < d.count ∧ j = i then revisionStep (d.revs i) e else d.revs j := by
  unfold Document.update
  by_cases hi : i < d.count <;> by_cases hj : j = i <;> simp [hi, hj]

theorem inv_update (d : Document) (i : Nat) (e : RevisionEvent) (he : Plain e) (h : Inv d) :
    Inv (d.update i e) := by
  obtain ⟨hc, hr, ht⟩ := update_fields d i e
  -- The state of each revision after the update, for `ready` and `superseded`.
  have ready_iff : ∀ j, ((d.update i e).revs j).state = .ready ↔ (d.revs j).state = .ready := by
    intro j; rw [update_revs]; split
    · rename_i hj; rw [hj.2]; exact plain_ready _ _ he
    · rfl
  have sup_iff : ∀ j,
      ((d.update i e).revs j).state = .superseded ↔ (d.revs j).state = .superseded := by
    intro j; rw [update_revs]; split
    · rename_i hj; rw [hj.2]; exact plain_superseded _ _ he
    · rfl
  constructor
  · intro k hk
    rw [hr] at hk
    obtain ⟨h1, h2⟩ := h.ready_in k hk
    exact ⟨hc ▸ h1, (ready_iff k).2 h2⟩
  · intro j hj hs
    rw [hr]; exact h.ready_is j (hc ▸ hj) ((ready_iff j).1 hs)
  · intro k j hk hj
    rw [hr] at hk
    rw [update_revs]; split
    · rename_i hji
      have hf := h.older k j hk hj
      rw [hji.2] at hf
      rcases hf with hf | hf
      · rw [final_stays _ _ hf]; exact Or.inl hf
      · rw [Model.final_sticky _ _ (Or.inr hf)]; exact Or.inr hf
    · exact h.older k j hk hj
  · intro j hj hs
    rw [hr]; exact h.newer j (hc ▸ hj) ((sup_iff j).1 hs)
  · intro j hj
    rw [hr]; rw [ht] at hj; exact h.texts j hj

theorem inv_step (d : Document) (a : DocAction) (h : Inv d) : Inv (step d a) := by
  cases a with
  | start =>
    constructor
    · intro k hk
      obtain ⟨h1, h2⟩ := h.ready_in k hk
      refine ⟨show k < d.count + 1 by omega, ?_⟩
      simp only [step]; rw [ite_eq_right (by omega)]; exact h2
    · intro j hj hs
      simp only [step] at hj hs ⊢
      by_cases he : j = d.count
      · rw [ite_eq_left he] at hs; simp [new_revision_state] at hs
      · rw [ite_eq_right he] at hs; exact h.ready_is j (by omega) hs
    · intro k j hk hj
      simp only [step] at hk ⊢
      have := (h.ready_in k hk).1
      rw [ite_eq_right (by omega)]; exact h.older k j hk hj
    · intro j hj hs
      simp only [step] at hj hs ⊢
      by_cases he : j = d.count
      · rw [ite_eq_left he] at hs; simp [new_revision_state] at hs
      · rw [ite_eq_right he] at hs; exact h.newer j (by omega) hs
    · intro j hj; exact h.texts j hj
  | finish i => exact inv_update d i _ trivial h
  | finishTooLarge i => exact inv_update d i _ trivial h
  | extractFailed i c => exact inv_update d i _ trivial h
  | extracted i n =>
    simp only [step]
    split
    · rename_i hc
      obtain ⟨hi, hready, hnot⟩ := hc
      have hup := extracted_from_uploaded _ _ hready hnot
      -- No ready revision is newer than `i`: revision `i` would then be final, not `uploaded`.
      have no_newer : ∀ k, d.ready = some k → k ≤ i := by
        intro k hk
        by_cases hki : i < k
        · rcases h.older k i hk hki with hf | hf <;> rw [hup] at hf <;> cases hf
        · omega
      constructor
      · intro k hk
        simp only [Option.some.injEq] at hk; subst hk
        exact ⟨hi, by simp; exact hready⟩
      · intro j hj hs
        simp only at hj hs ⊢
        by_cases hji : j = i
        · rw [hji]
        · rw [ite_eq_right hji] at hs
          by_cases hlt : j < i
          · rw [ite_eq_left hlt] at hs; exact absurd hs (newer_ready_not_ready _)
          · rw [ite_eq_right hlt] at hs
            have := no_newer j (h.ready_is j hj hs); omega
      · intro k j hk hj
        simp only [Option.some.injEq] at hk; subst hk
        simp only; rw [ite_eq_right (by omega), ite_eq_left hj]; exact newer_ready_final _
      · intro j hj hs
        simp only at hj hs ⊢
        by_cases hji : j = i
        · rw [ite_eq_left hji] at hs; rw [hready] at hs; cases hs
        · rw [ite_eq_right hji] at hs
          by_cases hlt : j < i
          · exact ⟨i, rfl, hlt⟩
          · rw [ite_eq_right hlt] at hs
            obtain ⟨k, hk, hjk⟩ := h.newer j hj hs
            have := no_newer k hk; omega
      · intro j hj
        simp only at hj ⊢
        split at hj
        · simp at hj
        · simp at hj; rw [hj]
    · rename_i hc
      have he : ∀ hi : i < d.count,
          ¬((revisionStep (d.revs i) (.extracted n)).state = .ready ∧
            (d.revs i).state ≠ .ready) := fun hi h' => hc ⟨hi, h'⟩
      -- The update changes nothing: the step leaves revision `i` as it is.
      have hsame : d.update i (.extracted n) = d := by
        unfold Document.update; split
        · rename_i hi
          rw [extracted_same _ _ (he hi)]
          cases d; simp only [Document.mk.injEq, and_true, true_and]
          funext j; split <;> simp_all
        · rfl
      rw [hsame]; exact h

theorem reachable_inv {d : Document} (h : Reachable d) : Inv d := by
  induction h with
  | empty => exact inv_empty
  | step a _ ih => exact inv_step _ a ih

theorem rev_in {d : Document} {i : Nat} (h : (d.rev i).state ≠ .awaitingUpload) :
    i < d.count ∧ d.rev i = d.revs i := by
  unfold Document.rev at h ⊢
  by_cases hi : i < d.count
  · exact ⟨hi, by simp [hi]⟩
  · rw [ite_eq_right hi] at h; exact absurd new_revision_state h

/-! ## The theorems of the 0078 table -/

/-- `one_ready`: a reachable document has at most one revision that is `ready`. -/
theorem one_ready {d : Document} (h : Reachable d) :
    ∀ i j, (d.rev i).state = .ready → (d.rev j).state = .ready → i = j := by
  intro i j hi hj
  obtain ⟨hi1, hi2⟩ := rev_in (by rw [hi]; simp)
  obtain ⟨hj1, hj2⟩ := rev_in (by rw [hj]; simp)
  have a := (reachable_inv h).ready_is i hi1 (hi2 ▸ hi)
  have b := (reachable_inv h).ready_is j hj1 (hj2 ▸ hj)
  rw [a] at b; exact Option.some.inj b

/-- `ready_pointer`: the ready revision of the document is `ready`, and a revision that is
`ready` is the ready revision of the document. -/
theorem ready_pointer {d : Document} (h : Reachable d) (i : Nat) :
    d.ready = some i ↔ (d.rev i).state = .ready := by
  constructor
  · intro hr
    obtain ⟨h1, h2⟩ := (reachable_inv h).ready_in i hr
    simp [Document.rev, h1, h2]
  · intro hs
    obtain ⟨h1, h2⟩ := rev_in (by rw [hs]; simp)
    exact (reachable_inv h).ready_is i h1 (h2 ▸ hs)

/-- `ready_never_older`: for each action, the number of the ready revision stays the same or
becomes larger, and a document that has a ready revision keeps one. -/
theorem ready_never_older {d : Document} (h : Reachable d) (a : DocAction) (i : Nat)
    (hr : d.ready = some i) : ∃ j, (step d a).ready = some j ∧ i ≤ j := by
  have inv := reachable_inv h
  cases a with
  | start => exact ⟨i, hr, Nat.le_refl i⟩
  | finish k => exact ⟨i, (update_fields d k _).2.1 ▸ hr, Nat.le_refl i⟩
  | finishTooLarge k => exact ⟨i, (update_fields d k _).2.1 ▸ hr, Nat.le_refl i⟩
  | extractFailed k c => exact ⟨i, (update_fields d k _).2.1 ▸ hr, Nat.le_refl i⟩
  | extracted k n =>
    simp only [step]
    split
    · rename_i hc
      obtain ⟨_, hready, hnot⟩ := hc
      have hup := extracted_from_uploaded _ _ hready hnot
      refine ⟨k, rfl, ?_⟩
      by_cases hki : k < i
      · rcases inv.older i k hr hki with hf | hf <;> rw [hup] at hf <;> cases hf
      · omega
    · exact ⟨i, (update_fields d k _).2.1 ▸ hr, Nat.le_refl i⟩

/-- `older_than_ready_final`: each revision older than the ready revision is `failed` or
`superseded`. -/
theorem older_than_ready_final {d : Document} (h : Reachable d) (i j : Nat)
    (hr : d.ready = some i) (hj : j < i) :
    (d.rev j).state = .failed ∨ (d.rev j).state = .superseded := by
  have inv := reachable_inv h
  have hjc : j < d.count := Nat.lt_trans hj (inv.ready_in i hr).1
  simp only [Document.rev, hjc, ite_true]
  exact inv.older i j hr hj

/-- `superseded_has_newer_ready`: a revision that is `superseded` is older than the ready
revision. -/
theorem superseded_has_newer_ready {d : Document} (h : Reachable d) (i : Nat)
    (hs : (d.rev i).state = .superseded) : ∃ j, d.ready = some j ∧ i < j := by
  obtain ⟨h1, h2⟩ := rev_in (by rw [hs]; simp)
  exact (reachable_inv h).newer i h1 (h2 ▸ hs)

/-- `failed_stays_in_document`: a revision that is `failed` stays `failed`, with the same class,
for each action on the document. -/
theorem failed_stays_in_document (d : Document) (a : DocAction) (i : Nat)
    (hf : (d.rev i).state = .failed) : (step d a).rev i = d.rev i := by
  obtain ⟨hi, hrev⟩ := rev_in (by rw [hf]; simp)
  have hfi : (d.revs i).state = .failed := hrev ▸ hf
  rw [hrev]
  -- An update keeps revision `i`: a step of 0049 leaves a `failed` revision as it is.
  have upd : ∀ k e, (d.update k e).rev i = d.revs i := by
    intro k e
    simp only [Document.rev, (update_fields d k e).1, hi, ite_true, update_revs]
    split
    · rename_i hk; rw [← hk.2]; exact final_stays _ _ hfi
    · rfl
  cases a with
  | start =>
    have h1 : i < d.count + 1 := by omega
    have h2 : i ≠ d.count := by omega
    simp [step, Document.rev, h1, h2]
  | finish k => exact upd k _
  | finishTooLarge k => exact upd k _
  | extractFailed k c => exact upd k _
  | extracted k n =>
    simp only [step]
    split
    · rename_i hc
      obtain ⟨_, hready, hnot⟩ := hc
      have hup := extracted_from_uploaded _ _ hready hnot
      simp only [Document.rev, hi, ite_true]
      by_cases hik : i = k
      · rw [hik] at hfi; rw [hup] at hfi; cases hfi
      · rw [ite_eq_right hik]
        split
        · exact final_stays _ _ hfi
        · rfl
    · exact upd k _

/-- `text_of_ready_only`: only the ready revision has text parts. -/
theorem text_of_ready_only {d : Document} (h : Reachable d) (i : Nat) (hi : i ∈ d.texts) :
    d.ready = some i :=
  (reachable_inv h).texts i hi

end Strata
