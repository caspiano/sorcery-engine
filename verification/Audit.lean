import Lean
import Sorcery

open Lean

-- Audit the compiled modules, including private declarations and generated lemmas.
run_cmd do
  let env ← getEnv
  let mut modules := #[]
  let mut proofs := 0
  for name in env.header.moduleNames, data in env.header.moduleData do
    unless (`Sorcery).isPrefixOf name do continue
    modules := modules.push name
    for decl in data.constants do
      match decl with
      | .axiomInfo a =>
        -- Lean emits unsafe compiler specializations as axioms. They cannot
        -- justify a proof. The dependency check below still examines every proof.
        unless a.isUnsafe do throwError "Local axiom {decl.name} in {name}"
      | .thmInfo _ =>
        proofs := proofs + 1
        for dep in ← collectAxioms decl.name do
          unless [`propext, `Classical.choice, `Quot.sound].contains dep do
            throwError "{decl.name} in {name} relies on {dep}"
      | _ => pure ()
  for file in ← System.FilePath.walkDir "Sorcery" do
    if file.extension == some "lean" then
      let name := String.toName ((file.withExtension "").toString.replace "/" ".")
      unless modules.contains name do throwError "Model missing from Sorcery imports: {name}"
  if proofs == 0 then throwError "No model proofs found"
  logInfo m!"Audited {proofs} theorem declarations across {modules.size} compiled modules."
