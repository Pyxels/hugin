# Fails when a module crate depends on another workspace crate than hugin-store.
# Only the bridge and the bindings generator may know every module.
[
  .packages[]
  | select(.name | IN("hugin-bridge", "hugin-bindgen") | not)
  | .name as $crate
  | .dependencies[]
  | select(.path != null and .name != "hugin-store")
  | "\($crate) must not depend on \(.name)"
]
| if length == 0 then true else error(join("; ")) end
