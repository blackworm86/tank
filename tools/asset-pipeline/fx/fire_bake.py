# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline, effects: fire and smoke simulated in Blender and rendered as flipbook frames.
#   blender -b --factory-startup -P tools/asset-pipeline/fx/fire_bake.py -- <variant> [frames]
# A Mantaflow gas simulation (fire and smoke from a noisy burning source) is baked, then every frame of the chosen stretch
# is rendered from the side seven times in Cycles: once for the fire's own light (blackbody emission, the smoke black,
# the alpha its coverage) and once for each of six suns (right, left, top, bottom, front, back) lighting the smoke with no
# fire, the "six-way" lightmaps a game blends by its own sun. Frames go to tools/asset-pipeline/out/fx/<variant>/ as EXR;
# tools/asset-pipeline/fx/fx_pack.py loops them, packs the atlases and computes the motion vectors.
import bpy, sys, os, math

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'out', 'fx')
# variant: domain size (x, z) in metres, resolution, source radius, fuel, how many frames to skip while it builds up,
# frame size in pixels, and the buoyancy / vorticity that shape it
VARIANTS = {
    'flame': dict(w=1.6, h=3.2, res=80, src=0.32, fuel=2.2, warm=36, px=(128, 256), alpha=1.0, beta=1.9, vort=0.4, flame_vort=1.4, burn=0.7, smoke=1.8, dens=1.4),
    'blaze': dict(w=3.0, h=4.5, res=88, src=0.9, fuel=1.8, warm=40, px=(192, 288), alpha=1.2, beta=1.6, vort=0.5, flame_vort=1.3, burn=0.65, smoke=2.2, dens=1.6),
}


def gpu():
    try:
        pr = bpy.context.preferences.addons['cycles'].preferences
        for t in ('OPTIX', 'CUDA', 'HIP', 'METAL', 'ONEAPI'):
            try:
                pr.compute_device_type = t; pr.get_devices()
                devs = [d for d in pr.devices if d.type == t]
                if devs:
                    for d in pr.devices: d.use = d.type == t
                    return t
            except TypeError:
                continue
    except Exception as e:
        print('gpu:', e)
    return None


def main(name, frames):
    V = VARIANTS[name]
    out = os.path.abspath(os.path.join(OUT, name)); os.makedirs(out, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    end = V['warm'] + frames + 2
    sc.frame_start, sc.frame_end = 1, end
    # the domain: a box standing on the ground, fire and smoke inside
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, V['h'] / 2)); dom = bpy.context.object; dom.name = 'DOMAIN'
    dom.scale = (V['w'], V['w'], V['h'])
    m = dom.modifiers.new('fluid', 'FLUID'); m.fluid_type = 'DOMAIN'; D = m.domain_settings
    D.domain_type = 'GAS'; D.resolution_max = V['res']; D.cache_directory = os.path.join(out, 'cache'); D.cache_type = 'ALL'
    D.cache_frame_start, D.cache_frame_end = 1, end
    D.alpha, D.beta, D.vorticity = V['alpha'], V['beta'], V['vort']
    D.flame_vorticity, D.burning_rate, D.flame_smoke, D.flame_ignition, D.flame_max_temp = V['flame_vort'], V['burn'], V['smoke'], 1.2, 3.0
    D.use_dissolve_smoke = True; D.dissolve_speed = 28; D.use_dissolve_smoke_log = True
    D.use_noise = True; D.noise_scale = 2; D.noise_strength = 1.2
    try: D.time_scale = 0.9
    except Exception: pass
    # the source: a flattened sphere at the foot, its fuel broken up by a moving noise so the fire flickers and tears
    bpy.ops.mesh.primitive_uv_sphere_add(radius=V['src'], location=(0, 0, 0.18)); src = bpy.context.object; src.name = 'SOURCE'; src.scale.z = 0.35
    f = src.modifiers.new('fluid', 'FLUID'); f.fluid_type = 'FLOW'; F = f.flow_settings
    F.flow_type = 'BOTH'; F.flow_behavior = 'INFLOW'; F.flow_source = 'MESH'; F.surface_distance = 0.6; F.fuel_amount = V['fuel']; F.temperature = 2.0; F.density = V['dens']
    F.subframes = 1
    tex = bpy.data.textures.new('flick', 'CLOUDS'); tex.noise_scale = 0.35; tex.noise_depth = 2
    F.use_texture = True; F.noise_texture = tex; F.texture_map_type = 'AUTO'; F.texture_size = 1.0
    F.texture_offset = 0.0
    F.keyframe_insert('texture_offset', frame=1); F.texture_offset = end * 0.06; F.keyframe_insert('texture_offset', frame=end)
    src.hide_render = True
    # the volume material: smoke from the density, fire from the flame and the temperature
    mat = bpy.data.materials.new('FIRE'); mat.use_nodes = True; nt = mat.node_tree; nt.nodes.clear()
    o = nt.nodes.new('ShaderNodeOutputMaterial'); pv = nt.nodes.new('ShaderNodeVolumePrincipled')
    nt.links.new(pv.outputs['Volume'], o.inputs['Volume'])
    pv.inputs['Density Attribute'].default_value = 'density'
    pv.inputs['Temperature Attribute'].default_value = 'temperature'
    pv.inputs['Color'].default_value = (0.42, 0.40, 0.38, 1)
    pv.inputs['Absorption Color'].default_value = (0.02, 0.02, 0.02, 1)
    pv.inputs['Density'].default_value = 9.0
    attr = nt.nodes.new('ShaderNodeAttribute'); attr.attribute_name = 'flame'
    mul = nt.nodes.new('ShaderNodeMath'); mul.operation = 'MULTIPLY'; mul.inputs[1].default_value = 3.5
    nt.links.new(attr.outputs['Fac'], mul.inputs[0]); nt.links.new(mul.outputs[0], pv.inputs['Blackbody Intensity'])
    pv.inputs['Temperature'].default_value = 1350
    dom.data.materials.append(mat)
    # bake
    bpy.context.view_layer.objects.active = dom; dom.select_set(True)
    print('BAKE', name, end, 'frames'); bpy.ops.fluid.bake_all(); print('BAKED')
    # camera from the side, orthographic, the domain filling the frame
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    cam.data.type = 'ORTHO'; cam.data.ortho_scale = V['h'] * 1.02
    cam.location = (0, -12, V['h'] / 2); cam.rotation_euler = (math.radians(90), 0, 0)
    r = sc.render; r.engine = 'CYCLES'; r.resolution_x, r.resolution_y = V['px']; r.resolution_percentage = 100; r.film_transparent = True
    dev = gpu(); sc.cycles.device = 'GPU' if dev else 'CPU'; print('DEVICE', dev or 'CPU')
    sc.cycles.samples = 24; sc.cycles.use_denoising = True; sc.cycles.volume_step_rate = 1.0; sc.cycles.volume_max_steps = 256
    sc.view_settings.view_transform = 'Standard'
    r.image_settings.file_format = 'OPEN_EXR'; r.image_settings.color_depth = '16'; r.image_settings.color_mode = 'RGBA'
    w = bpy.data.worlds.new('w'); w.use_nodes = True; sc.world = w
    w.node_tree.nodes['Background'].inputs['Strength'].default_value = 0.0
    suns = {}
    for k, rot in {'R': (0, 90, 0), 'L': (0, -90, 0), 'T': (0, 0, 0), 'B': (180, 0, 0), 'F': (-90, 0, 0), 'K': (90, 0, 0)}.items():
        # each sun shines along -Z of its own frame: T from above, R from +x (the frame's right), F from the camera's side
        l = bpy.data.objects.new('SUN.' + k, bpy.data.lights.new('SUN.' + k, 'SUN')); l.data.energy = 4.0; l.data.angle = math.radians(8)
        l.rotation_euler = tuple(math.radians(a) for a in rot); sc.collection.objects.link(l); suns[k] = l
    bbi = pv.inputs['Blackbody Intensity']
    col = pv.inputs['Color']
    for fr in range(V['warm'], V['warm'] + frames):
        sc.frame_set(fr)
        # the fire's own light: no suns, the smoke black (it only hides what is behind)
        for l in suns.values(): l.hide_render = True
        nt.links.new(mul.outputs[0], bbi); col.default_value = (0, 0, 0, 1)
        r.filepath = os.path.join(out, f'e_{fr - V["warm"]:03d}.exr'); bpy.ops.render.render(write_still=True)
        # the smoke lit from each side, no fire
        for lk in list(nt.links):
            if lk.to_socket == bbi: nt.links.remove(lk)
        bbi.default_value = 0.0; col.default_value = (0.42, 0.40, 0.38, 1)
        for k, l in suns.items():
            for l2 in suns.values(): l2.hide_render = l2 is not l
            r.filepath = os.path.join(out, f'{k}_{fr - V["warm"]:03d}.exr'); bpy.ops.render.render(write_still=True)
        print('FRAME', fr - V['warm'], flush=True)
    print('DONE', name)


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    main(argv[0] if argv else 'flame', int(argv[1]) if len(argv) > 1 else 80)
