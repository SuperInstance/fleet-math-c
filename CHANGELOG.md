# Changelog

## 0.2.0

Breaking:
- `fleet_holonomy_check` and `fleet_manhattan_distance` are now `unsafe`.
- `fleet_is_rigid` is renamed `fleet_edge_count_can_be_rigid`: it only counts edges.
- `snap` and `batch_snap` return `Option`.
- Missing, empty or unrepresentable input gives -1 or false, where it used to pass, wrap or panic. The zero vector and NaN have no direction (-1).

Also: the holonomy product is exact; the static and shared libraries the README promised are now built.

## 0.1.0

First release.
