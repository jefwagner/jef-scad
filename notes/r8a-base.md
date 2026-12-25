# R8a, local half: the base

Measured 2026-12-22 on `dev` at `93f00b0`, in the container, before any change.

| What | Result |
|---|---|
| `pytest`, collected | 3718 tests (sorted ids, sha256 `56724de2ea30a736`) |
| `pytest -m grid`, collected | 8388 cells (sha256 `2e147aa71a1f2017`) |
| `pytest` | 3695 passed, 23 skipped, 0 failed; 8 min 14 s, file by file, 6 at a time |
| `pytest -m grid` | 8383 passed, 5 xfailed; 17 min 14 s, with builds running beside it |
| `cargo test --release` | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| the wheel | `jefscad-0.1.0-cp312-cp312-manylinux_2_35_x86_64.whl`, 1,347,765 bytes |

Neither suite's time is comparable with the 15-minute bar: the first ran in parallel,
the second shared the machine. R7 measured 12 min 42 s and 13 min 19 s alone.

The wheel held `__init__.py`, `_jefscad.cpython-312-x86_64-linux-gnu.so`,
`_jefscad.pyi`, `dice.py`, `py.typed`, `viewers.py` and the dist-info (`METADATA`,
`WHEEL`, `RECORD`, an SBOM). `METADATA` had 12 `Requires-Dist` lines and no license,
summary, classifiers or URLs.

## Durations

Seconds per test function, all its cases together, from the 6-at-a-time run; they are
about 2.5 times what the same tests take alone, so read them as a ranking. Functions
over 2 s:

| Test function | Cases | Total | Slowest case |
|---|---|---|---|
| `test_gap1_extrusion.py::test_curved_wall_against_a_crossing_solid` | 54 | 273.4 | 14.7 |
| `test_coincident_partial.py::test_partial_overlap` | 500 | 103.5 | 0.5 |
| `test_dice_refined.py::test_refined_die_is_above_the_floor` | 28 | 97.8 | 7.3 |
| `test_step_pcurves.py::test_a_part_on_the_bspline_surface` | 12 | 94.3 | 18.0 |
| `test_mesher_causes.py::test_a_torus_cut_near_a_tangent_plane` | 24 | 94.2 | 8.0 |
| `test_scale_curved.py::test_curved_boolean_scale` | 198 | 91.6 | 6.5 |
| `test_curved_curved.py::test_curved_curved` | 114 | 72.7 | 2.3 |
| `test_gap4_cone_torus.py::test_an_affinely_coaxial_pair_with_an_elliptic_torus` | 45 | 66.9 | 3.3 |
| `test_gap4_cone_torus.py::test_an_elliptic_cone_cut_by_a_plane` | 27 | 65.8 | 15.1 |
| `test_gap2_torus_plane.py::test_tilted_plane_against_a_torus` | 48 | 47.3 | 2.6 |
| `test_step_intersection_curves.py::test_numeric_edges_export_as_intersection_curves` | 18 | 45.8 | 5.8 |
| `test_dice_standard_set.py::test_single_glyph_die_engraves` | 16 | 42.7 | 4.0 |
| `test_gap2_torus_plane.py::test_special_plane_against_a_torus` | 120 | 41.6 | 1.9 |
| `test_revolve.py::test_coaxial_pairs_obey_inclusion_exclusion` | 30 | 40.5 | 2.2 |
| `test_gap4_cone_torus.py::test_an_elliptic_torus_cut_by_a_plane` | 27 | 40.1 | 4.3 |
| `test_gap4_cone_torus.py::test_an_elliptic_cone_and_an_unscaled_extrusion` | 9 | 37.2 | 11.3 |
| `test_dice_d4.py::test_d4_engraves_three_glyphs_per_face` | 4 | 32.3 | 9.4 |
| `test_revolve.py::test_revolve_matches_primitive_under_a_box_cut` | 9 | 32.3 | 12.7 |
| `test_plane_arc_extrusion.py::test_plane_tool_on_arc_extrusion` | 66 | 31.1 | 1.7 |
| `test_boolean_transform.py::test_matches_the_part_built_in_place` | 121 | 26.3 | 0.8 |
| `test_plane_ellipse_extrusion.py::test_plane_tool_on_elliptical_extrusion` | 54 | 26.0 | 1.7 |
| `test_dice_d4.py::test_refined_d4_meets_the_floor_and_target` | 4 | 25.5 | 6.8 |
| `test_ellipse_pairs.py::test_elliptical_wall_pair` | 36 | 23.5 | 2.9 |
| `test_gap4_ellipsoid.py::test_an_ellipsoid_and_an_unscaled_extrusion` | 27 | 20.2 | 1.2 |
| `test_step_export.py::test_the_corpus_at_other_scales` | 64 | 20.0 | 7.0 |
| `test_grid.py::test_grid_sample_cell` | 165 | 19.1 | 18.9 |
| `test_gap4_cone_torus.py::test_an_elliptic_torus_and_an_unscaled_box` | 9 | 18.5 | 4.4 |
| `test_scale_robust.py::test_extreme_scale_labels` | 8 | 17.7 | 2.6 |
| `test_mesher_causes.py::test_a_pole_pcurve_is_judged_in_3d` | 3 | 16.9 | 6.1 |
| `test_mesher_causes.py::test_a_bridge_along_another_faces_segment_is_split` | 9 | 16.2 | 4.2 |
| `test_step_pcurves.py::test_a_part_per_surface_kind` | 27 | 16.2 | 2.7 |
| `test_scale_robust.py::test_octahedron_labels_scale_invariant` | 5 | 15.9 | 6.2 |
| `test_gap4_cone_torus.py::test_the_in_repo_reader_checks_the_new_forms` | 3 | 12.7 | 4.3 |
| `test_dice_standard_set.py::test_engraving_order_does_not_matter` | 1 | 12.6 | 12.6 |
| `test_gap2_torus_plane.py::test_gap2_grid_cell_meshes` | 32 | 12.5 | 3.9 |
| `test_coincident.py::test_coincident` | 138 | 12.1 | 0.3 |
| `test_r3_tangency.py::test_truncated_steinmetz_at_a_small_scale` | 2 | 11.6 | 5.9 |
| `test_plane_curved.py::test_plane_tool_on_curved_solid_scaled` | 48 | 11.5 | 1.4 |
| `test_boolean_transform.py::test_transform_of_a_boolean_result` | 121 | 11.3 | 0.3 |
| `test_boolean_transform.py::test_rotate_then_stretch_a_boolean_result` | 36 | 11.1 | 0.4 |
| `test_gap4_cone_torus.py::test_an_elliptic_torus_alone` | 9 | 11.1 | 1.9 |
| `test_probes.py::test_probe` | 19 | 10.9 | 4.2 |
| `test_gap4_ellipsoid.py::test_an_ellipsoid_and_an_unscaled_box` | 27 | 9.7 | 1.1 |
| `test_step_export.py::test_the_corpus_exports_valid_step` | 32 | 8.6 | 5.3 |
| `test_dice_standard_set.py::test_d20_regular_engraves` | 1 | 8.3 | 8.3 |
| `test_step_ocp_corpus.py::test_ocp_reads_the_corpus` | 96 | 8.1 | 0.8 |
| `test_grid_kernel_causes.py::test_cone_and_a_crossing_puck` | 1 | 8.1 | 8.1 |
| `test_dice_standard_set.py::test_d100_regular_engraves` | 1 | 7.0 | 7.0 |
| `test_mesher_causes.py::test_a_one_segment_closed_path_cut_through_its_centre` | 6 | 6.3 | 1.9 |
| `test_grid_kernel_causes.py::test_cone_tip_cut_off_by_a_crossing_frustum` | 1 | 6.3 | 6.3 |
| `test_step_pcurves.py::test_g5_lens` | 9 | 6.3 | 1.0 |
| `test_gap4_ellipsoid.py::test_an_ellipsoid_alone` | 9 | 6.2 | 1.1 |
| `test_gap4_cone_torus.py::test_an_elliptic_cone_and_an_unscaled_box` | 9 | 6.0 | 1.7 |
| `test_coincident_partial.py::test_a_boss_centred_on_the_plate_edge` | 36 | 6.0 | 0.3 |
| `test_curved_pairs.py::test_curved_pair` | 7 | 5.8 | 2.1 |
| `test_curved.py::test_steinmetz_truncated_intersection` | 1 | 5.8 | 5.8 |
| `test_grid_kernel_causes.py::test_sphere_and_a_long_crossing_cylinder` | 1 | 5.7 | 5.7 |
| `test_coincident_partial.py::test_sweeps_cut_through_the_axis_at_other_angles` | 64 | 5.6 | 0.2 |
| `test_coincident_r4.py::test_inclusion_exclusion` | 18 | 5.2 | 0.8 |
| `test_dice_standard_set.py::test_d12_oblique_engraves` | 1 | 4.9 | 4.9 |
| `test_plane_curved.py::test_plane_tool_on_curved_solid` | 24 | 4.2 | 1.4 |
| `test_step_pcurves.py::test_the_reader_finds_a_wrong_pcurve` | 3 | 4.2 | 3.6 |
| `test_boolean_transform.py::test_a_pattern_of_an_engraved_part_is_one_compile_and_cheap_transforms` | 1 | 4.2 | 4.2 |
| `test_g6_flush_faces.py::test_a_bezier_extrusion_against_itself` | 36 | 4.1 | 0.2 |
| `test_coincident_r4.py::test_required_coincident_case` | 36 | 4.0 | 0.4 |
| `test_stubs.py::test_stubtest_finds_no_drift` | 1 | 3.7 | 3.7 |
| `test_plane_arc_extrusion.py::test_arc_extrusion_as_tool` | 33 | 3.7 | 0.2 |
| `test_grid_kernel_causes.py::test_cone_and_an_overlapping_tube` | 1 | 3.7 | 3.7 |
| `test_curved_curved.py::test_ball_with_a_drilled_hole_and_a_flat` | 3 | 3.5 | 1.2 |
| `test_mesher_causes.py::test_crossing_cylinders_of_different_radii` | 3 | 3.4 | 1.3 |
| `test_gap4_ellipsoid.py::test_a_scaled_line_revolve_against_a_box` | 18 | 3.1 | 0.3 |
| `test_scale_robust.py::test_extreme_scale_squares` | 13 | 3.1 | 0.3 |
| `test_dice_polytope_workflow.py::test_irregular_polytope_engraving_and_stl_round_trip` | 1 | 3.0 | 3.0 |
| `test_g6_flush_faces.py::test_a_bezier_extrusion_stacked_on_a_prism` | 18 | 2.9 | 0.2 |
| `test_g6_flush_faces.py::test_flush_cylinders_split_their_crossing_rims` | 9 | 2.8 | 0.4 |
| `test_r3_tangency.py::test_bore_whose_wall_passes_through_a_cone_apex` | 3 | 2.7 | 0.9 |
| `test_boolean_transform.py::test_scaled_planar_booleans_at_every_scale` | 15 | 2.7 | 0.3 |
| `test_scale_robust.py::test_octahedron_squares_all_faces_scale_invariant` | 5 | 2.6 | 0.8 |
| `test_scale_robust.py::test_octahedron_single_square_each_face` | 40 | 2.4 | 0.1 |
| `test_parallel_ruled_walls.py::test_parallel_curved_walls` | 45 | 2.3 | 0.1 |
| `test_revolve.py::test_washer_minus_a_torus_groove` | 3 | 2.2 | 0.8 |
| `test_g6_flush_faces.py::test_a_pillow_stacked_on_a_wavy_square_shares_its_corners` | 9 | 2.2 | 0.3 |
| `test_boolean_errors.py::test_multi_tool_engraving_failure_has_operand_context` | 1 | 2.2 | 2.2 |
| `test_unit_scale_d8.py::test_unit_scale_d8_matches_the_scaled_up_model` | 1 | 2.0 | 2.0 |
