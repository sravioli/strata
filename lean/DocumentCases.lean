/-
`lake exe document-cases`: the cases of the differential test of tech design 0078.

It lists each list of actions of the bound, in order of length, and writes each list with the
document that the model gives for it, one case on each line. A list is left out when an earlier
list ends with the same action and gives the same document, with the same revisions that were
`uploaded` at least one time: then the two lists test the same step. The output is the same on
each run, so CI compares it byte for byte with `lean/cases/document.json`.

Revision numbers in the output are the numbers of the database: index `i` is revision `i + 1`.
-/
import Strata.Model.Document
import Std.Data.HashSet

open Strata.Model

/-- The bound of 0078. -/
def maxRevisions : Nat := 3
def maxActions : Nat := 6
/-- One class with no retry and one class with one retry. The other classes act as one of them. -/
def classes : List FailureClass := [.malformedFile, .extractionCrash]

def stateName : RevisionState → String
  | .awaitingUpload => "AwaitingUpload" | .uploaded => "Uploaded" | .ready => "Ready"
  | .failed => "Failed" | .superseded => "Superseded"

def className : FailureClass → String
  | .fileTooLarge => "FileTooLarge" | .extractionTimeout => "ExtractionTimeout"
  | .extractionMemory => "ExtractionMemory" | .extractionCrash => "ExtractionCrash"
  | .extractionOutputTooLarge => "ExtractionOutputTooLarge"
  | .archiveTooLarge => "ArchiveTooLarge" | .unsupportedFormat => "UnsupportedFormat"
  | .encryptedFile => "EncryptedFile" | .malformedFile => "MalformedFile"
  | .invalidOutput => "InvalidOutput" | .parserNotEnabled => "ParserNotEnabled"

def quote (s : String) : String := "\"" ++ s ++ "\""

def jsonList (xs : List String) : String := "[" ++ ",".intercalate xs ++ "]"

def actionJson : DocAction → String
  | .start => "{\"action\":\"start\"}"
  | .finish i => s!"\{\"action\":\"finish\",\"revision\":{i + 1}}"
  | .finishTooLarge i => s!"\{\"action\":\"finishTooLarge\",\"revision\":{i + 1}}"
  | .extracted i n => s!"\{\"action\":\"extracted\",\"revision\":{i + 1},\"no_text\":{n}}"
  | .extractFailed i c =>
    s!"\{\"action\":\"extractFailed\",\"revision\":{i + 1},\"class\":{quote (className c)}}"

def revisionJson (r : Revision) : String :=
  let cls := match r.errorClass with | some c => quote (className c) | none => "null"
  s!"\{\"state\":{quote (stateName r.state)},\"retry_mark\":{r.retryMark}," ++
    s!"\"error_class\":{cls},\"no_text\":{r.noText}}"

def documentJson (d : Document) : String :=
  let revs := (List.range d.count).map fun i => revisionJson (d.rev i)
  let ready := match d.ready with | some i => toString (i + 1) | none => "null"
  let texts := (d.texts.mergeSort (· ≤ ·)).map fun i => toString (i + 1)
  s!"\{\"revisions\":{jsonList revs},\"ready_revision\":{ready},\"texts\":{jsonList texts}}"

/-- A list of actions in the search: the document, the revisions that were `uploaded` at least
one time, and the actions, last first. -/
structure Node where
  doc : Document
  uploaded : List Nat
  actions : List DocAction

/-- The actions that the API or the worker can make at this point (0078, "The cases"). -/
def next (n : Node) : List DocAction :=
  let d := n.doc
  let start := if d.count < maxRevisions then [DocAction.start] else []
  let perRevision := (List.range d.count).flatMap fun i =>
    let s := (d.rev i).state
    let finish :=
      if s = .awaitingUpload ∨ s = .superseded then [DocAction.finish i, .finishTooLarge i]
      else []
    let extract :=
      if i ∈ n.uploaded then
        [DocAction.extracted i false, .extracted i true] ++ classes.map (DocAction.extractFailed i)
      else []
    finish ++ extract
  start ++ perRevision

def apply (n : Node) (a : DocAction) : Node :=
  let d := step n.doc a
  let up := (List.range d.count).filter fun i => i ∈ n.uploaded ∨ (d.rev i).state = .uploaded
  { doc := d, uploaded := up, actions := a :: n.actions }

/-- The key of a list: its last action, its document, and the revisions that were `uploaded`. -/
def key (n : Node) : String :=
  let last := match n.actions with | a :: _ => actionJson a | [] => ""
  last ++ documentJson n.doc ++ toString n.uploaded

def caseJson (n : Node) : String :=
  s!"\{\"actions\":{jsonList (n.actions.reverse.map actionJson)},\"document\":{documentJson n.doc}}"

/-- Each case of the bound, in order of length. -/
def cases : List Node := Id.run do
  let mut seen : Std.HashSet String := {}
  let mut frontier : List Node := [{ doc := Document.empty, uploaded := [], actions := [] }]
  let mut out : Array Node := #[]
  for _ in [0:maxActions] do
    let mut level : Array Node := #[]
    for n in frontier do
      for a in next n do
        let m := apply n a
        let k := key m
        if !seen.contains k then
          seen := seen.insert k
          level := level.push m
    out := out ++ level
    frontier := level.toList
  return out.toList

def main : IO Unit := do
  let cs := cases
  let classNames := jsonList (classes.map fun c => quote (className c))
  IO.println s!"\{\"bound\":\{\"revisions\":{maxRevisions},\"actions\":{maxActions},\"classes\":{classNames}},"
  IO.println "\"cases\":["
  let lines := cs.map caseJson
  let n := lines.length
  for (l, i) in lines.zip (List.range n) do
    IO.println (if i + 1 < n then l ++ "," else l)
  IO.println "]}"
