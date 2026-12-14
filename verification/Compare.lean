import Spec

-- This driver consumes only fixtures from compare.py. Each case supplies an ID,
-- grid size, symmetry, palette size, colour byte and independent bits.
def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line := (← input.getLine).trim
    if line.isEmpty then break
    let [id, width, symmetry, count, colour, raw] := line.splitOn " "
      | throw (IO.userError "expected six fields")
    let ns := "app.users".toUTF8.data.toList.map UInt8.toNat
    let frame := Spec.field ns ++ Spec.field (Spec.decimal id.toNat!)
    let n := width.toNat!
    let cells := raw.toList.toArray
    let bits := fun i => cells[i]! == '1'
    let grid ← match symmetry.toNat! with
      | 1 => pure (Spec.grid bits n)
      | 2 => pure (Spec.gridVertical bits n)
      | 3 => pure (Spec.gridNone bits n)
      | _ => throw (IO.userError "unknown symmetry")
    let mut out := ""
    for y in [:n] do
      for x in [:n] do
        out := out.push (if grid x y then '1' else '0')
    IO.println s!"{frame} {colour.toNat! % count.toNat!} {out}"
