# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 3: the kit.
# Geometry Nodes groups, one per family of parts, built by code so they can be read, diffed and rebuilt; once built
# they are ordinary node groups in the saved .blend and can be opened and tuned in Blender's node editor.
#
# Blender's frame: X to the vehicle's left, -Y forward, Z up (the glTF exporter turns it into the game's Y up, +Z
# forward). Every group's parameters are its inputs; materials are inputs too, so the palette stays in the spec.
import bpy

# ---- A small builder for node trees ---------------------------------------------------------------------------
class Tree:
    """A Geometry Nodes group: inputs [(name, kind, default)], kind 'float' | 'int' | 'vector' | 'material'."""
    KINDS = {'float': 'NodeSocketFloat', 'int': 'NodeSocketInt', 'vector': 'NodeSocketVector', 'material': 'NodeSocketMaterial', 'geometry': 'NodeSocketGeometry'}

    def __init__(self, name, inputs):
        old = bpy.data.node_groups.get(name)
        if old: bpy.data.node_groups.remove(old)
        t = self.t = bpy.data.node_groups.new(name, 'GeometryNodeTree')
        t.interface.new_socket('Geometry', in_out='OUTPUT', socket_type='NodeSocketGeometry')
        for nm, kind, dv in inputs:
            s = t.interface.new_socket(nm, in_out='INPUT', socket_type=self.KINDS[kind])
            if dv is not None and kind != 'material': s.default_value = dv
        self.gi = t.nodes.new('NodeGroupInput'); self.go = t.nodes.new('NodeGroupOutput'); self.x = 0

    def i(self, name): return self.gi.outputs[name]

    def set(self, sock, v):
        if v is None: return
        if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, sock)
        else: sock.default_value = v

    def n(self, kind, props=None, **ins):
        node = self.t.nodes.new(kind); self.x += 180; node.location = (self.x, 0)
        for k, v in (props or {}).items(): setattr(node, k, v)
        for k, v in ins.items(): self.set(node.inputs[k.replace('__', ' ')], v)
        return node

    # maths (sockets or numbers)
    def m(self, op, a, b=None):
        nd = self.n('ShaderNodeMath', {'operation': op}); self.set(nd.inputs[0], a)
        if b is not None: self.set(nd.inputs[1], b)
        return nd.outputs[0]
    def add(self, a, b): return self.m('ADD', a, b)
    def sub(self, a, b): return self.m('SUBTRACT', a, b)
    def mul(self, a, b): return self.m('MULTIPLY', a, b)
    def div(self, a, b): return self.m('DIVIDE', a, b)
    def xyz(self, x=0.0, y=0.0, z=0.0):
        nd = self.n('ShaderNodeCombineXYZ'); self.set(nd.inputs['X'], x); self.set(nd.inputs['Y'], y); self.set(nd.inputs['Z'], z); return nd.outputs[0]

    # geometry
    def cube(self, size, mat): return self.setmat(self.n('GeometryNodeMeshCube', Size=size).outputs['Mesh'], mat)
    def cyl(self, r, depth, verts, mat, r2=None):
        if r2 is None: g = self.n('GeometryNodeMeshCylinder', Vertices=verts, Radius=r, Depth=depth).outputs['Mesh']
        else: g = self.n('GeometryNodeMeshCone', Vertices=verts, Radius__Bottom=r, Radius__Top=r2, Depth=depth).outputs['Mesh']
        return self.setmat(g, mat)
    def move(self, g, t=(0, 0, 0), r=(0, 0, 0), s=(1, 1, 1)):
        nd = self.n('GeometryNodeTransform', Geometry=g, Translation=t, Scale=s)
        nd.inputs['Rotation'].default_value = r
        return nd.outputs['Geometry']
    def join(self, *gs):
        nd = self.n('GeometryNodeJoinGeometry')
        for g in reversed(gs): self.t.links.new(g, nd.inputs['Geometry'])
        return nd.outputs['Geometry']
    def setmat(self, g, mat, sel=None):
        nd = self.n('GeometryNodeSetMaterial', Geometry=g, Material=mat)
        if sel is not None: self.set(nd.inputs['Selection'], sel)
        return nd.outputs['Geometry']
    def out(self, g): self.t.links.new(g, self.go.inputs['Geometry']); return self.t

    def prism(self, pts, width, mat):
        """A side profile [(y, z) sockets or numbers, ...] in Blender's YZ plane, pushed out `width` along X and
        centred on X 0: a closed solid. The points go round so the face looks to +X (see the hull)."""
        circ = self.n('GeometryNodeMeshCircle', {'fill_type': 'NGON'}, Vertices=len(pts)).outputs['Mesh']
        sw = self.n('GeometryNodeIndexSwitch', {'data_type': 'VECTOR'})
        while len([s for s in sw.inputs[1:] if s.bl_idname != 'NodeSocketVirtual']) < len(pts): sw.index_switch_items.new()
        items = [s for s in sw.inputs[1:] if s.bl_idname != 'NodeSocketVirtual']
        for s, (py, pz) in zip(items, pts): self.set(s, self.xyz(0.0, py, pz))
        self.set(sw.inputs['Index'], self.n('GeometryNodeInputIndex').outputs[0])
        face = self.n('GeometryNodeSetPosition', Geometry=circ, Position=sw.outputs[0]).outputs['Geometry']
        ext = self.n('GeometryNodeExtrudeMesh', Mesh=face, Offset=self.xyz(width, 0, 0)).outputs['Mesh']
        back = self.n('GeometryNodeFlipFaces', Mesh=face).outputs['Mesh']
        solid = self.n('GeometryNodeMergeByDistance', Geometry=self.join(ext, back)).outputs['Geometry']
        return self.setmat(self.move(solid, self.xyz(self.mul(width, -0.5), 0, 0)), mat)


# ---- The kit --------------------------------------------------------------------------------------------------
def build_kit():
    """Builds (or rebuilds) every kit group. Returns their names."""
    made = []

    # A tracked hull: sponsons over the tracks (flat roof, sloped glacis, upright rear) and the lower hull between them.
    # NoseRake slopes the nose under the glacis: its bottom edge set that far back (0 = upright).
    T = Tree('RL.HullTracked', [('Length', 'float', 6.3), ('Width', 'float', 2.9), ('Roof', 'float', 2.5), ('Sponson', 'float', 1.2),
                                ('Nose', 'float', 1.4), ('GlacisTop', 'float', 1.55), ('Belly', 'float', 0.45), ('LowWidth', 'float', 1.9),
                                ('LowNose', 'float', 2.75), ('NoseRake', 'float', 0.0), ('Taper', 'float', 0.0), ('Paint', 'material', None), ('Paint2', 'material', None)])
    hz = T.mul(T.i('Length'), 0.5); nhz = T.mul(hz, -1.0)
    # the profile, front at -Y; listed so its face looks to +X
    up = T.prism([(hz, T.i('Roof')), (T.mul(T.i('GlacisTop'), -1.0), T.i('Roof')), (nhz, T.i('Nose')), (T.add(nhz, T.i('NoseRake')), T.i('Sponson')), (hz, T.i('Sponson'))], T.i('Width'), T.i('Paint'))
    # Taper leans the upper hull's sides in: at the roof each side is that much narrower than at the sponson (0 = upright);
    # x falls linearly with height, so every face stays flat
    sp = T.n('ShaderNodeSeparateXYZ', Vector=T.n('GeometryNodeInputPosition').outputs[0])
    hn = T.n('ShaderNodeMath', {'operation': 'DIVIDE', 'use_clamp': True}); T.set(hn.inputs[0], T.sub(sp.outputs['Z'], T.i('Sponson'))); T.set(hn.inputs[1], T.sub(T.i('Roof'), T.i('Sponson')))
    sx = T.sub(1.0, T.div(T.mul(T.i('Taper'), hn.outputs[0]), T.mul(T.i('Width'), 0.5)))
    up = T.n('GeometryNodeSetPosition', Geometry=up, Position=T.xyz(T.mul(sp.outputs['X'], sx), sp.outputs['Y'], sp.outputs['Z'])).outputs['Geometry']
    low = T.prism([(T.sub(hz, 0.1), T.add(T.i('Sponson'), 0.02)), (T.add(nhz, T.add(0.02, T.i('NoseRake'))), T.add(T.i('Sponson'), 0.02)), (T.mul(T.i('LowNose'), -1.0), T.i('Belly')), (T.sub(hz, 0.1), T.i('Belly'))], T.i('LowWidth'), T.i('Paint2'))
    T.out(T.join(up, low)); made.append('RL.HullTracked')

    # A road wheel (a pair seen as one), on the X axis: rubber rim, the disc standing out of it, the hub.
    T = Tree('RL.RoadWheel', [('Radius', 'float', 0.37), ('Width', 'float', 0.42), ('Sides', 'int', 9), ('Rubber', 'material', None), ('Disc', 'material', None), ('Hub', 'material', None)])
    rim = T.cyl(T.i('Radius'), T.i('Width'), T.i('Sides'), T.i('Rubber'))
    face = T.n('GeometryNodeMeshCircle', {'fill_type': 'NGON'}, Vertices=T.i('Sides'), Radius=T.mul(T.i('Radius'), 0.72)).outputs['Mesh']  # the disc: one flat face a side
    half = T.add(T.mul(T.i('Width'), 0.5), 0.012)
    disc = T.setmat(T.join(T.move(face, T.xyz(0, 0, half)), T.move(T.n('GeometryNodeFlipFaces', Mesh=face).outputs['Mesh'], T.xyz(0, 0, T.mul(half, -1.0)))), T.i('Disc'))
    hub = T.move(T.cyl(T.mul(T.i('Radius'), 0.25), T.add(T.i('Width'), 0.1), 4, T.i('Hub')), r=(0, 0, 0.785))
    T.out(T.move(T.join(rim, disc, hub), r=(0, 1.5708, 0))); made.append('RL.RoadWheel')

    # A cast turret: the ring, a body tapering up, a flattened dome on it.
    # Seat lowers the body alone: Blender 5's cone stands on its base, so the body comes out H/2 above the ring; Seat
    # H/2 sets it back on the ring under the dome (0 keeps the old placement, which the raider tank is built around).
    T = Tree('RL.TurretCast', [('Ring', 'float', 0.72), ('Body', 'float', 0.66), ('Top', 'float', 0.55), ('Height', 'float', 0.38), ('Dome', 'float', 0.5), ('Sides', 'int', 12), ('Turn', 'float', 0.0),
                               ('Seat', 'float', 0.0), ('Paint', 'material', None), ('Paint2', 'material', None)])
    ring = T.move(T.cyl(T.i('Ring'), 0.1, T.i('Sides'), T.i('Paint2')), T.xyz(0, 0, 0.05))
    body = T.move(T.cyl(T.i('Body'), T.i('Height'), T.i('Sides'), T.i('Paint'), r2=T.i('Top')), T.xyz(0, 0, T.sub(T.add(0.1, T.mul(T.i('Height'), 0.5)), T.i('Seat'))))
    sph = T.n('GeometryNodeMeshUVSphere', Segments=T.i('Sides'), Rings=6, Radius=T.i('Top')).outputs['Mesh']
    zpos = T.n('ShaderNodeSeparateXYZ', Vector=T.n('GeometryNodeInputPosition').outputs[0]).outputs['Z']
    half = T.n('GeometryNodeDeleteGeometry', {'domain': 'POINT'}, Geometry=sph, Selection=T.m('LESS_THAN', zpos, -0.001)).outputs['Geometry']
    dome = T.move(T.setmat(half, T.i('Paint')), T.xyz(0, 0, T.add(0.1, T.i('Height'))), s=T.xyz(1, 1, T.i('Dome')))
    # Turn (radians) spins the faceted body and dome on the vertical: a corner or a flat to the front
    tn = T.n('GeometryNodeTransform', Geometry=T.join(body, dome)); T.t.links.new(T.xyz(0, 0, T.i('Turn')), tn.inputs['Rotation'])
    T.out(T.join(ring, tn.outputs['Geometry'])); made.append('RL.TurretCast')

    # A welded slab turret (modern tanks): seen from above a flat face at the front (Face wide, Front ahead of the
    # ring), cheeks angled back to the full Width (Cheek long), straight sides to the Back; walls Height tall, a flat
    # roof; the ring under it. Built as a plan outline pushed up, then stood on the ring. The walls lean in to shed
    # hits: at the roof each side comes in by Side, the front face and cheeks go back by Rake, the rear by RearRake
    # (all 0 = upright walls); the roof is the base outline shrunk, so every face stays flat.
    T = Tree('RL.TurretWedge', [('Ring', 'float', 1.0), ('Width', 'float', 3.0), ('Front', 'float', 2.0), ('Back', 'float', -1.6), ('Face', 'float', 1.1),
                                ('Cheek', 'float', 1.0), ('Height', 'float', 0.85), ('Side', 'float', 0.0), ('Rake', 'float', 0.0), ('RearRake', 'float', 0.0), ('Undercut', 'float', 0.0),
                                ('Paint', 'material', None), ('Paint2', 'material', None)])
    hw = T.mul(T.i('Width'), 0.5); hf = T.mul(T.i('Face'), 0.5); nhw = T.mul(hw, -1.0); nhf = T.mul(hf, -1.0)
    nF = T.mul(T.i('Front'), -1.0); nFC = T.mul(T.sub(T.i('Front'), T.i('Cheek')), -1.0); nB = T.mul(T.i('Back'), -1.0)
    # the plan in the prism's (y, z) plane: y is Blender's Y (-forward), z is minus Blender's X; listed so the top looks up
    body = T.prism([(nF, hf), (nFC, hw), (nB, hw), (nB, nhw), (nFC, nhw), (nF, nhf)], T.i('Height'), T.i('Paint'))
    body = T.move(body, T.xyz(0, 0, T.add(0.08, T.mul(T.i('Height'), 0.5))), r=(0, -1.5708, 0))
    body = T.n('GeometryNodeFlipFaces', Mesh=body).outputs['Mesh']  # turned on its side the solid comes out inside out: every face looks outward again
    # lean the walls: h 0 at the base, 1 at the roof; x scaled toward the centre, y toward the ring (front and rear apart)
    sp = T.n('ShaderNodeSeparateXYZ', Vector=T.n('GeometryNodeInputPosition').outputs[0])
    px, py, pz = sp.outputs['X'], sp.outputs['Y'], sp.outputs['Z']
    hn = T.n('ShaderNodeMath', {'operation': 'DIVIDE', 'use_clamp': True}); T.set(hn.inputs[0], T.sub(pz, 0.08)); T.set(hn.inputs[1], T.i('Height')); h = hn.outputs[0]
    sx = T.sub(1.0, T.div(T.mul(T.i('Side'), h), hw))
    fr = T.m('LESS_THAN', py, 0.0)  # 1 ahead of the ring (-Y), 0 behind it
    k = T.add(T.mul(fr, T.div(T.i('Rake'), T.i('Front'))), T.mul(T.sub(1.0, fr), T.div(T.i('RearRake'), nB)))
    sy = T.sub(1.0, T.mul(k, h))
    # the bustle's floor rises toward the rear by Undercut (0 = flat): behind the ring the base lifts with y, the roof stays
    lift = T.mul(T.mul(T.sub(1.0, fr), T.div(py, nB)), T.mul(T.i('Undercut'), T.sub(1.0, h)))
    body = T.n('GeometryNodeSetPosition', Geometry=body, Position=T.xyz(T.mul(px, sx), T.mul(py, sy), T.add(pz, lift))).outputs['Geometry']
    ring = T.move(T.cyl(T.i('Ring'), 0.1, 16, T.i('Paint2')), T.xyz(0, 0, 0.05))
    T.out(T.join(ring, body)); made.append('RL.TurretWedge')

    # A gun: a sleeve at the trunnions, the barrel forward (-Y), a muzzle brake.
    T = Tree('RL.Barrel', [('Length', 'float', 1.6), ('Radius', 'float', 0.055), ('Sleeve', 'float', 0.09), ('SleeveLength', 'float', 0.32), ('Brake', 'float', 0.085), ('BrakeLength', 'float', 0.2),
                           ('Sides', 'int', 8), ('Paint2', 'material', None), ('Steel', 'material', None), ('Dark', 'material', None)])
    along = (1.5708, 0, 0)  # a cylinder on Z turned onto -Y
    sl = T.move(T.cyl(T.i('Sleeve'), T.i('SleeveLength'), T.i('Sides'), T.i('Paint2')), T.xyz(0, T.mul(T.i('SleeveLength'), -0.35), 0), r=along)
    br = T.move(T.cyl(T.i('Radius'), T.i('Length'), T.i('Sides'), T.i('Steel')), T.xyz(0, T.mul(T.i('Length'), -0.5), 0), r=along)
    mb = T.move(T.cyl(T.i('Brake'), T.i('BrakeLength'), T.i('Sides'), T.i('Dark')), T.xyz(0, T.add(T.mul(T.i('Length'), -1.0), T.mul(T.i('BrakeLength'), 0.4)), 0), r=along)
    T.out(T.join(sl, br, mb)); made.append('RL.Barrel')

    # A box (details, ropes, rails): Size is X (width), Y (length), Z (height).
    T = Tree('RL.Box', [('Size', 'vector', (1, 1, 1)), ('Mat', 'material', None)])
    T.out(T.cube(T.i('Size'), T.i('Mat'))); made.append('RL.Box')

    # A cylinder on Z (rolls, tubes, lenses, aerials when Base is 1: standing on its foot).
    T = Tree('RL.Cylinder', [('Radius', 'float', 0.1), ('Length', 'float', 1.0), ('Sides', 'int', 8), ('Base', 'float', 0.0), ('Mat', 'material', None)])
    T.out(T.move(T.cyl(T.i('Radius'), T.i('Length'), T.i('Sides'), T.i('Mat')), T.xyz(0, 0, T.mul(T.mul(T.i('Length'), 0.5), T.i('Base'))))); made.append('RL.Cylinder')

    # A welded plate lying on +Z: the sheet, four bolt heads, rust weeping from its lower (+Y) edge.
    T = Tree('RL.Plate', [('Width', 'float', 1.0), ('Length', 'float', 0.6), ('Thick', 'float', 0.04), ('Bolts', 'float', 1.0), ('Mat', 'material', None), ('Bolt', 'material', None), ('Rust', 'material', None)])
    sheet = T.move(T.cube(T.xyz(T.i('Width'), T.i('Length'), T.i('Thick')), T.i('Mat')), T.xyz(0, 0, T.mul(T.i('Thick'), 0.5)))
    bolts = []
    for sx, sy in ((-1, -1), (1, -1), (-1, 1), (1, 1)):  # bolt heads as squares of paint (two triangles each); Bolts 0 leaves them off
        sq = T.n('GeometryNodeMeshGrid', Size__X=T.mul(0.07, T.i('Bolts')), Size__Y=T.mul(0.07, T.i('Bolts')), Vertices__X=2, Vertices__Y=2).outputs['Mesh']
        bolts.append(T.move(T.setmat(sq, T.i('Bolt')), T.xyz(T.mul(T.sub(T.mul(T.i('Width'), 0.5), 0.07), sx), T.mul(T.sub(T.mul(T.i('Length'), 0.5), 0.07), sy), T.add(T.i('Thick'), 0.004))))
    weep = T.move(T.setmat(T.n('GeometryNodeMeshGrid', Size__X=T.mul(T.i('Width'), 0.85), Size__Y=0.05, Vertices__X=2, Vertices__Y=2).outputs['Mesh'], T.i('Rust')), T.xyz(0, T.sub(T.mul(T.i('Length'), 0.5), 0.03), T.add(T.i('Thick'), 0.003)))
    T.out(T.join(sheet, weep, *bolts)); made.append('RL.Plate')

    # A hazard stripe lying on +Z: Count blocks along X, every other one dark.
    T = Tree('RL.Stripe', [('Width', 'float', 2.6), ('Length', 'float', 0.22), ('Count', 'int', 8), ('A', 'material', None), ('B', 'material', None)])
    # a painted strip: one row of Count quads (two triangles a block), the odd faces dark
    grid = T.n('GeometryNodeMeshGrid', Size__X=T.i('Width'), Size__Y=T.i('Length'), Vertices__X=T.add(T.i('Count'), 1), Vertices__Y=2).outputs['Mesh']
    grid = T.move(grid, (0, 0, 0.008))
    odd = T.m('FLOORED_MODULO', T.n('GeometryNodeInputIndex').outputs[0], 2.0)
    T.out(T.setmat(T.setmat(grid, T.i('A')), T.i('B'), sel=T.m('GREATER_THAN', odd, 0.5))); made.append('RL.Stripe')

    # An engine grille lying on +Z: the dark well and Slats across it.
    T = Tree('RL.Grille', [('Width', 'float', 0.86), ('Length', 'float', 0.5), ('Slats', 'int', 5), ('Well', 'material', None), ('Slat', 'material', None)])
    well = T.move(T.cube(T.xyz(T.i('Width'), T.i('Length'), 0.04), T.i('Well')), T.xyz(0, 0, 0.02))
    ls = T.n('GeometryNodeMeshLine', {'mode': 'END_POINTS'}, Count=T.i('Slats'), Start__Location=T.xyz(0, T.add(T.mul(T.i('Length'), -0.5), 0.07), 0.05), Offset=T.xyz(0, T.sub(T.mul(T.i('Length'), 0.5), 0.07), 0.05)).outputs['Mesh']
    sl = T.n('GeometryNodeMeshCube', Size=T.xyz(T.sub(T.i('Width'), 0.06), 0.05, 0.02)).outputs['Mesh']
    slats = T.setmat(T.n('GeometryNodeRealizeInstances', Geometry=T.n('GeometryNodeInstanceOnPoints', Points=ls, Instance=sl).outputs['Instances']).outputs['Geometry'], T.i('Slat'))
    T.out(T.join(well, slats)); made.append('RL.Grille')

    # A canvas bundle: a soft box with rolled ends along X.
    T = Tree('RL.Bundle', [('Width', 'float', 1.0), ('Length', 'float', 0.78), ('Height', 'float', 0.42), ('Mat', 'material', None)])
    core = T.move(T.cube(T.xyz(T.i('Width'), T.sub(T.i('Length'), T.i('Height')), T.i('Height')), T.i('Mat')), T.xyz(0, 0, T.mul(T.i('Height'), 0.5)))
    rolls = [T.move(T.cyl(T.mul(T.i('Height'), 0.5), T.i('Width'), 6, T.i('Mat')), T.xyz(0, T.mul(T.mul(T.sub(T.i('Length'), T.i('Height')), 0.5), s), T.mul(T.i('Height'), 0.5)), r=(0, 1.5708, 0)) for s in (-1, 1)]
    T.out(T.join(core, *rolls)); made.append('RL.Bundle')

    # A jerrycan standing on its foot: Width X, Thick Y, Height Z, the pressed X on both faces.
    T = Tree('RL.Jerrycan', [('Width', 'float', 0.34), ('Thick', 'float', 0.15), ('Height', 'float', 0.46), ('Mat', 'material', None), ('Rib', 'material', None)])
    can = T.move(T.cube(T.xyz(T.i('Width'), T.i('Thick'), T.i('Height')), T.i('Mat')), T.xyz(0, 0, T.mul(T.i('Height'), 0.5)))
    ribs = [T.move(T.cube(T.xyz(0.04, T.add(T.i('Thick'), 0.02), T.mul(T.i('Height'), 1.05)), T.i('Rib')), T.xyz(0, 0, T.mul(T.i('Height'), 0.5)), r=(0, a, 0)) for a in (0.62, -0.62)]
    T.out(T.join(can, *ribs)); made.append('RL.Jerrycan')

    # A track shoe (the game lays the chain): Width X, Length Y, Thick Z, a grouser across it.
    T = Tree('RL.TrackShoe', [('Width', 'float', 0.48), ('Length', 'float', 0.26), ('Thick', 'float', 0.07), ('Mat', 'material', None), ('Grouser', 'material', None)])
    pad = T.cube(T.xyz(T.i('Width'), T.sub(T.i('Length'), 0.02), T.i('Thick')), T.i('Mat'))
    gr = T.move(T.cube(T.xyz(T.i('Width'), 0.07, 0.035), T.i('Grouser')), T.xyz(0, 0, T.mul(T.i('Thick'), 0.6)))
    T.out(T.join(pad, gr)); made.append('RL.TrackShoe')
    return made
