# Visual logic and animation — 0.9.0

## Logic graph

Select a scene node and open Logic graph in the bottom tool strip. Add up to eight event chains, each with up to six sequential actions. Available events are start, enter, leave, action inside, land and every tick. Actions emit the existing node signal, set/toggle visibility, increment integer state, and set speed or spin. Apply graph validates and generates Rhai in the existing node script. The first comment stores structured graph data. Reopen an unchanged generated script to edit the graph; handwritten or modified scripts require explicit replacement confirmation. Changes are saved and undoable as ordinary project edits. Unapplied drafts are session-local and can be lost when changing selection.

Graph execution uses the existing fixed-step script runtime and its limits, scope and signal handling. It does not expose arbitrary ECS components, typed data ports, branching wires, variables beyond existing script state, or freeform node placement.

## Animation graph

Select an animated GLB model, open Animation graph, and choose Idle and optionally Move. During play the renderer observes actual world displacement, holds the moving state briefly between simulation ticks, and uses Bevy AnimationTransitions for 150 ms crossfades. The Move clip repeats; Idle uses the existing loop setting. Without a Move clip, the old single-clip behavior remains. Clip selection is saved in project.json. Changing the imported model clears both clip selections.

This first state machine has two fixed states; no jump/attack states, animation events, blend trees, root motion or custom transition conditions yet. CPU layout screenshots do not prove GPU playback quality.
