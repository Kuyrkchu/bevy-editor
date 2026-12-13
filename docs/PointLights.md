# Point lights

1. Open a 3D scene, add a Light node and position it above the floor.
2. Select it. Under the inspector's appearance card, set its colour, intensity (lumens), range (metres), or Cast shadows.
3. Save, reopen, press F5, then export. In the exported game the light uses the same scene fields; it isn't tied to the editor camera.

Old scenes without a `point_light` field keep 400,000 lm, a 24 m range and no point-light shadow map. Project version stays unchanged. The scene's existing global directional light is separate and has not been changed.

## GPU check before release

Use a neutral cube over a floor, with a second cube outside the point light's range. Compare 0, 5,000 and 30,000 lm; then move the second cube across the range and toggle the point shadow map. Check the same shot in the editor, F5 and standalone export with the same project files. Use strong light colour to distinguish the point light from the default directional light. Record GPU/backend and smoke results on Linux and Windows; passing saved-data tests alone does not establish visual parity.
