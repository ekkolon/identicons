import Spec

-- This driver consumes only fixtures from compare.py. Each case supplies an ID,
-- grid size, colour byte and independent bits derived by Python's hashlib.
def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line := (← input.getLine).trim
    if line.isEmpty then break
    let [id, width, colour, raw] := line.splitOn " "
      | throw (IO.userError "expected four fields")
    let ns := "app.users".toUTF8.data.toList.map UInt8.toNat
    let frame := Spec.field ns ++ Spec.field (Spec.decimal id.toNat!)
    let n := width.toNat!
    let cells := raw.toList.toArray
    let bits := fun i => cells[i]! == '1'
    let mut out := ""
    for y in [:n] do
      for x in [:n] do
        out := out.push (if Spec.grid bits n x y then '1' else '0')
    IO.println s!"{frame} {Spec.colour Fin.val colour.toNat!} {out}"
