import Std
namespace Spec

-- A function of independent pattern bits, after the blank remapping.
def foldCol (n x : Nat) := min x (n - 1 - x)
def grid (bits : Nat → Bool) (n x y : Nat) :=
  bits (y * ((n+1)/2) + foldCol n x)

theorem mirror (bits : Nat → Bool) (n x y : Nat) (hx : x < n) :
    grid bits n (n-1-x) y = grid bits n x y := by
  unfold grid foldCol
  rw [show n-1-(n-1-x) = x by omega, Nat.min_comm]

def gridVertical (bits : Nat → Bool) (n x y : Nat) :=
  bits (foldCol n y * n + x)

def gridNone (bits : Nat → Bool) (n x y : Nat) :=
  bits (y * n + x)

theorem mirrorVertical (bits : Nat → Bool) (n x y : Nat) (hy : y < n) :
    gridVertical bits n x (n-1-y) = gridVertical bits n x y := by
  unfold gridVertical foldCol
  rw [show n-1-(n-1-y) = y by omega, Nat.min_comm]

theorem paletteIndexAny (size b : Nat) (positive : 0 < size) :
    b % size < size := Nat.mod_lt _ positive

theorem independent (w x y : Nat) (hx : x < w) :
    (y*w+x)/w = y ∧ (y*w+x)%w = x := by
  rw [Nat.add_comm, Nat.add_mul_div_right _ _ (by omega : w > 0),
      Nat.div_eq_of_lt hx, Nat.zero_add, Nat.add_mul_mod_self_right,
      Nat.mod_eq_of_lt hx]
  exact ⟨rfl,rfl⟩

def colour (table : Fin 64 → Nat) (b : Nat) :=
  table ⟨b % 64, Nat.mod_lt _ (by decide)⟩

theorem paletteIndex (b : Nat) : b % 64 < 64 := Nat.mod_lt _ (by decide)

theorem axis (edge pitch n i k : Nat) (fit : pitch*n ≤ edge)
    (hi : i < n) (hk : k < pitch) :
    (edge-pitch*n)/2 + pitch*i + k < edge := by
  have h := Nat.mul_le_mul_left pitch hi
  rw [Nat.mul_succ] at h
  omega

def pixel (edge x y channel : Nat) := (y*edge+x)*3+channel

theorem rgbBound (edge x y c : Nat) (hx : x < edge) (hy : y < edge) (hc : c < 3) :
    pixel edge x y c < edge*edge*3 := by
  have h := Nat.mul_le_mul_right edge hy
  rw [Nat.succ_mul] at h
  unfold pixel
  omega

-- Bounds for the checked strided-renderer preflight and active row slices.
theorem stridedBound (edge stride rowLen row offset : Nat)
    (hr : row < edge) (ho : offset < rowLen) :
    row*stride + offset < (edge-1)*stride + rowLen := by
  have h := Nat.mul_le_mul_right stride (show row ≤ edge-1 by omega)
  omega

theorem stridedDisjoint (stride rowLen row : Nat) (h : rowLen ≤ stride) :
    row*stride + rowLen ≤ (row+1)*stride := by
  rw [Nat.succ_mul]
  omega

-- Packed pixels use ceil(edge/8) bytes per scanline.
theorem indexedByteBound (edge x : Nat) (hx : x < edge) :
    x/8 < (edge+7)/8 := by omega

theorem rgbaBufferFits (edge : Nat) (h : edge ≤ 8192) :
    edge*edge*4 < 2^31 := by
  have hh : edge*edge ≤ 8192*8192 := Nat.mul_le_mul h h
  exact Nat.lt_of_le_of_lt (Nat.mul_le_mul_right 4 hh) (by decide)

theorem decimalLimit (id : Fin (2^64)) : id.val < 10^20 := by
  exact Nat.lt_trans id.isLt (by decide)

#print axioms mirror
#print axioms mirrorVertical
#print axioms paletteIndexAny
#print axioms independent
#print axioms paletteIndex
#print axioms axis
#print axioms rgbBound
#print axioms stridedBound
#print axioms stridedDisjoint
#print axioms indexedByteBound
#print axioms rgbaBufferFits
#print axioms decimalLimit
end Spec

namespace Spec
def digitsValue : List Nat → Nat
 | [] => 0
 | x :: xs => x + 10 * digitsValue xs

def digits (n : Nat) : List Nat :=
  if n < 10 then [n] else n%10 :: digits (n/10)
termination_by n
decreasing_by omega

theorem roundTrip (n : Nat) : digitsValue (digits n) = n := by
  induction n using Nat.strongRecOn with
  | ind n ih =>
    rw [digits]
    split
    · simp [digitsValue]
    · rw [digitsValue, ih (n/10) (by omega)]
      omega

theorem injective (m n : Nat) (h : digits m = digits n) : m = n := by
  simpa only [roundTrip] using congrArg digitsValue h

theorem lengthBound (k n : Nat) (hk : 0 < k) (hn : n < 10^k) :
    (digits n).length ≤ k := by
  induction k generalizing n with
  | zero => omega
  | succ k ih =>
    rw [digits]
    split
    · simp
    · rw [Nat.pow_succ] at hn
      have pos : 0 < k := by
        apply Classical.byContradiction
        intro h
        have h0 : k = 0 := by omega
        subst k
        simp at hn
        omega
      rw [List.length_cons]
      exact Nat.succ_le_succ (ih (n/10) pos (by omega))

theorem u64Length (n : Fin (2^64)) : (digits n.val).length ≤ 20 :=
  lengthBound 20 n.val (by decide) (decimalLimit n)

#print axioms roundTrip
#print axioms injective
#print axioms lengthBound
#print axioms u64Length
end Spec

namespace Spec

-- Byte values are naturals, so the length argument also works for arbitrary lists.
def bigEndian : Nat → Nat → List Nat
  | 0, _ => []
  | k+1, n => bigEndian k (n/256) ++ [n%256]

def readBE (xs : List Nat) := xs.foldl (fun acc b => 256*acc+b) 0

theorem prefixSize (k n : Nat) : (bigEndian k n).length = k := by
  induction k generalizing n with
  | zero => rfl
  | succ k ih => simp [bigEndian, ih]

theorem lengthRoundTrip (k n : Nat) (h : n < 256^k) :
    readBE (bigEndian k n) = n := by
  induction k generalizing n with
  | zero => simp at h; simp [readBE, bigEndian, h]
  | succ k ih =>
    rw [Nat.pow_succ] at h
    have rec := ih (n/256) (by omega)
    simp only [bigEndian, readBE, List.foldl_append, List.foldl_cons, List.foldl_nil] at rec ⊢
    omega

def field (xs : List Nat) := bigEndian 8 xs.length ++ xs

def splitField (frame : List Nat) : List Nat × List Nat :=
  let n := readBE (frame.take 8)
  let rest := frame.drop 8
  (rest.take n, rest.drop n)

theorem splitRoundTrip (xs tail : List Nat) (h : xs.length < 2^64) :
    splitField (field xs ++ tail) = (xs, tail) := by
  have bound : xs.length < 256^8 := h
  have size := prefixSize 8 xs.length
  have keep : ∀ l, (bigEndian 8 xs.length ++ l).take 8 = bigEndian 8 xs.length := by
    intro l
    exact size ▸ List.take_left (l₁ := bigEndian 8 xs.length) (l₂ := l)
  have skip : ∀ l, (bigEndian 8 xs.length ++ l).drop 8 = l := by
    intro l
    exact size ▸ List.drop_left (l₁ := bigEndian 8 xs.length) (l₂ := l)
  simp [splitField, field, List.append_assoc, keep, skip, lengthRoundTrip 8 xs.length bound]

theorem framing (ns seed ns' seed' : List Nat)
    (a : ns.length < 2^64) (b : seed.length < 2^64)
    (c : ns'.length < 2^64) (d : seed'.length < 2^64)
    (h : field ns ++ field seed = field ns' ++ field seed') :
    ns = ns' ∧ seed = seed' := by
  have both := congrArg splitField h
  rw [splitRoundTrip _ _ a, splitRoundTrip _ _ c] at both
  have t := congrArg Prod.snd both
  have u := congrArg (fun x => splitField (x ++ [])) t
  change splitField (field seed ++ []) = splitField (field seed' ++ []) at u
  rw [splitRoundTrip _ _ b, splitRoundTrip _ _ d] at u
  exact ⟨congrArg Prod.fst both, congrArg Prod.fst u⟩

#print axioms prefixSize
#print axioms lengthRoundTrip
#print axioms splitRoundTrip
#print axioms framing
end Spec

namespace Spec

-- Decimal bytes in the order hashed by the public numeric helper.
def decimal (n : Nat) := (digits n).reverse.map (fun d => 48 + d)

theorem asciiRoundTrip (n : Nat) :
    digitsValue (((decimal n).map (fun b => b - 48)).reverse) = n := by
  simp [decimal, List.map_map, Function.comp_def, Nat.add_sub_cancel_left, roundTrip]

theorem asciiInjective (m n : Nat) (h : decimal m = decimal n) : m = n := by
  rw [← asciiRoundTrip m, h, asciiRoundTrip n]

theorem decimalRange (n : Nat) : ∀ b ∈ decimal n, 48 ≤ b ∧ b ≤ 57 := by
  have digit : ∀ a ∈ digits n, a < 10 := by
    induction n using Nat.strongRecOn with
    | ind n ih =>
      rw [digits]
      split
      · simp_all
      · intro a ha
        rcases List.mem_cons.mp ha with h | h
        · omega
        · exact ih (n/10) (by omega) a h
  intro b hb
  obtain ⟨a, ha, rfl⟩ := List.mem_map.mp hb
  have := digit a (List.mem_reverse.mp ha)
  omega

theorem windowBound (row width : Nat) (r : row < 27) (w : width ≤ 27) :
    row*width/8 + 8 ≤ 96 := by
  have h := Nat.mul_le_mul_right width (show row ≤ 26 by omega)
  omega

#print axioms asciiRoundTrip
#print axioms asciiInjective
#print axioms decimalRange
#print axioms windowBound
end Spec
