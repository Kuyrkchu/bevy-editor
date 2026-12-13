# Studio tools — 0.8.9

## Geometry / CSG (0.8.6 scope)

In Modeling → Forma, expand CSG Builder. Choose union, difference or intersection, a box base and box/cylinder/sphere operand. Set size, radius, depth and offset; Build recipe writes the Forma-Pipe code. Then generate a new GLB using a separately installed trusted Forma 0.4.6 CLI. The temporary cutter is excluded from scene exports using an underscore-prefixed local mesh variable. The generated GLB is imported without overwriting existing assets.

This is parametric primitive CSG, not vertex/edge/face editing of imported meshes. Forma is not required for terrain export.

## Materials (0.8.7 scope)

Select a box, sphere or cylinder. Open Materials; choose Matte, Steel, Stone or Brass, then tune base color, roughness, metallic and optional PNG texture. Copy material and apply to another supported node in the same editor session. Existing node properties drive the actual Bevy PBR material and are saved with the project. Imported GLB materials and per-face assignments are not overridden.

## ECS (0.8.8 scope)

Select a node and open ECS. In the running editor the panel reports the matching Bevy entity, actual transform and visibility, and presence of supported mesh, material, light, world-root and animation components. It is read-only and shows no live data in CPU UI snapshot tests. Authoring still uses the existing Inspector. Arbitrary component registration, reflection-based editing and custom schemas are future work.

## Terrain (0.8.9 scope)

Open Terrain. Sculpt a 33×33 heightmap using raise, lower, smooth and flatten brushes. Adjust radius, strength and world size; undo up to 32 strokes. Export GLB writes a new asset and, when there is room in the scene, adds a model node. The asset uses indexed triangles and normals. Exported geometry survives project save/load and game export. The heightmap draft and undo stack are session-local; re-opening an exported GLB does not restore the brush data. Terrain-accurate physics, texture painting, chunking and live 3D sculpting are not implemented. Existing runtime collision uses node bounds, so terrain is a visual model by default.
