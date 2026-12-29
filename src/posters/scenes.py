"""The ten 3D scenes of the poster series "One light". Run by build.mjs in Blender 5.2, without a window:
blender -b --factory-startup --python-exit-code 1 -P scenes.py -- <folder> <width> <samples> <names...>"""
import bpy, math, random, sys, time
import numpy as np
from mathutils import Vector, noise
OUT, WIDTH, SAMPLES, *NAMES = sys.argv[sys.argv.index('--') + 1:]
WIDTH, SAMPLES = int(WIDTH), int(SAMPLES)

def lin(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in c) + (1,)
EMBER, ROSE, VIOLET, INDIGO, NIGHT, LIGHT = map(lin, ('#FB923C', '#F472B6', '#A855F7', '#6366F1', '#07080E', '#ECEEF6'))

class Nodes:
    """Small helper: n('Type', prop=…, Input=value or socket) returns the node."""
    def __init__(s, tree): s.t = tree
    def __call__(s, kind, inputs=None, **props):
        x = s.t.nodes.new('ShaderNode' + kind)
        for k, v in props.items(): setattr(x, k, v)
        for k, v in (inputs or {}).items():
            if isinstance(v, bpy.types.NodeSocket): s.t.links.new(v, x.inputs[k])
            else: x.inputs[k].default_value = v
        return x
    def ramp(s, fac, stops, mode='LINEAR'):
        r = s('ValToRGB', {'Fac': fac}); e = r.color_ramp.elements; r.color_ramp.interpolation = mode
        while len(e) < len(stops): e.new(.5)
        for x, (p, c) in zip(e, stops): x.position = p; x.color = c if isinstance(c, tuple) else (c, c, c, 1)
        return r.outputs['Color']
    def math(s, op, a, b=0): return s('Math', {0: a, 1: b}, operation=op).outputs[0]

def material(name='m'):
    m = bpy.data.materials.new(name); m.use_nodes = True; m.node_tree.nodes.clear(); n = Nodes(m.node_tree)
    return m, n, n('OutputMaterial')
def surface(color=(.02, .02, .03, 1), rough=.5, metal=0, bump=None, coat=0, scale=1, grain=0, **more):
    m, n, o = material(); at = n('TexCoord').outputs['Object']; inp = {'Base Color': color, 'Roughness': rough, 'Metallic': metal, 'Coat Weight': coat, **more}
    if grain:
        t = n('TexNoise', {'Vector': at, 'Scale': 3 * scale, 'Detail': 9, 'Roughness': .65}).outputs['Fac']
        inp['Base Color'] = n.ramp(t, [(.3, tuple(c * (1 - grain) for c in color[:3]) + (1,)), (.7, color)])
        inp['Roughness'] = n.ramp(t, [(.3, max(.03, rough - .12)), (.7, min(1, rough + .12))])
    if bump:
        t = n('TexNoise', {'Vector': at, 'Scale': bump[0], 'Detail': 8, 'Roughness': .6}).outputs['Fac']
        inp['Normal'] = n('Bump', {'Height': t, 'Strength': bump[1], 'Distance': bump[2]}).outputs['Normal']
    n.t.links.new(n('BsdfPrincipled', inp).outputs[0], o.inputs[0]); return m
def glow(color, seen, cast=None):
    """A light that shows its own colour to the camera (seen) and lights the scene with its own strength (cast)."""
    m, n, o = material(); power = seen
    if cast is not None:
        p = n('LightPath').outputs['Is Camera Ray']; power = n.math('ADD', n.math('MULTIPLY', p, seen - cast), cast)
    n.t.links.new(n('Emission', {'Color': color, 'Strength': power}).outputs[0], o.inputs[0]); return m
def starlight(seen, cast):
    """The dot of the logo: rose at the top left, ember at the bottom right."""
    m, n, o = material(); s = n('SeparateXYZ', {'Vector': n('TexCoord').outputs['Window']})
    g = n('SeparateXYZ', {'Vector': n('TexCoord').outputs['Generated']}).outputs
    f = n.math('ADD', n.math('MULTIPLY', g['X'], .5), n.math('MULTIPLY', n.math('SUBTRACT', 1, g['Z']), .5))
    c = n.ramp(f, [(.15, (.95, .10, .42, 1)), (.85, (1, .24, .03, 1))]); p = n('LightPath').outputs['Is Camera Ray']
    n.t.links.new(n('Emission', {'Color': c, 'Strength': n.math('ADD', n.math('MULTIPLY', p, seen - cast), cast)}).outputs[0], o.inputs[0]); return m

def add(ob, m=None, smooth=False, bevel=0, segments=4):
    if m: ob.data.materials.append(m)
    if bevel:
        b = ob.modifiers.new('b', 'BEVEL'); b.width = bevel; b.segments = segments; b.limit_method = 'ANGLE'; b.harden_normals = True
    if smooth or bevel: ob.data.shade_smooth()
    return ob
def box(at, size, m, bevel=0, rot=(0, 0, 0), segments=4):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at, rotation=rot); ob = bpy.context.object; ob.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False); return add(ob, m, bevel=bevel, segments=segments)
def ball(at, r, m): bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=at, segments=128, ring_count=64); return add(bpy.context.object, m, True)
def rod(at, r, h, m, rot=(0, 0, 0), bevel=0): bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=h, location=at, rotation=rot, vertices=160); return add(bpy.context.object, m, True, bevel)
def grid(x, y, nx, ny, height, m, at=(0, 0, 0), warp=None):
    """A ground made from height(X, Y), both numpy arrays."""
    X, Y = np.meshgrid(np.linspace(*x, nx), np.linspace(*y, ny)); Z = height(X, Y)
    v = np.stack([X, Y, Z], -1).reshape(-1, 3).astype('f'); i = np.arange(nx * ny).reshape(ny, nx)
    f = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
    me = bpy.data.meshes.new('g'); me.vertices.add(len(v)); me.vertices.foreach_set('co', v.ravel()); me.loops.add(f.size); me.loops.foreach_set('vertex_index', f.ravel().astype('i'))
    me.polygons.add(len(f)); me.polygons.foreach_set('loop_start', np.arange(0, f.size, 4, dtype='i')); me.update(calc_edges=True)
    ob = bpy.data.objects.new('g', me); ob.location = at; bpy.context.collection.objects.link(ob); return add(ob, m, True)
def line(points, r, m, radii=None):
    c = bpy.data.curves.new('c', 'CURVE'); c.dimensions = '3D'; c.bevel_depth = r; c.bevel_resolution = 3; s = c.splines.new('POLY'); s.points.add(len(points) - 1)
    for i, (p, q) in enumerate(zip(s.points, points)): p.co = (*q, 1); p.radius = radii[i] if radii else 1
    ob = bpy.data.objects.new('c', c); bpy.context.collection.objects.link(ob); c.materials.append(m); return ob
def area(at, to, size, power, color=(1, 1, 1), sizey=None):
    d = bpy.data.lights.new('a', 'AREA'); d.energy = power; d.color = color[:3]; d.size = size
    if sizey: d.shape = 'RECTANGLE'; d.size_y = sizey
    ob = bpy.data.objects.new('a', d); ob.location = at; ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat('-Z', 'Y').to_euler(); bpy.context.collection.objects.link(ob); ob.visible_camera = False; return ob
def sun(direction, power, color, angle=.01):
    d = bpy.data.lights.new('s', 'SUN'); d.energy = power; d.color = color[:3]; d.angle = angle
    ob = bpy.data.objects.new('s', d); ob.rotation_euler = Vector(direction).to_track_quat('-Z', 'Y').to_euler(); bpy.context.collection.objects.link(ob)
def camera(at, to, lens, shift=(0, 0), focus=None, stop=2.8):
    d = bpy.data.cameras.new('c'); d.lens = lens; d.sensor_fit = 'VERTICAL'; d.sensor_height = 36; d.shift_x, d.shift_y = shift; d.clip_end = 5000; d.clip_start = .001
    if focus is not None: d.dof.use_dof = True; d.dof.focus_distance = (Vector(focus) - Vector(at)).length; d.dof.aperture_fstop = stop
    ob = bpy.data.objects.new('c', d); ob.location = at; ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat('-Z', 'Y').to_euler(); bpy.context.collection.objects.link(ob); bpy.context.scene.camera = ob
def sky(stops, strength=1, seen=None):
    """stops: height above the horizon from 0 (level) to 1 (straight up)."""
    w = bpy.data.worlds.new('w'); bpy.context.scene.world = w; w.use_nodes = True; w.node_tree.nodes.clear(); n = Nodes(w.node_tree)
    z = n('SeparateXYZ', {'Vector': n('TexCoord').outputs['Generated']}).outputs['Z']
    n.t.links.new(n('Background', {'Color': n.ramp(z, stops, 'EASE'), 'Strength': strength}).outputs[0], n('OutputWorld').inputs[0])
def haze(at, size, density, color=(1, 1, 1, 1), forward=.3):
    m, n, o = material(); n.t.links.new(n('VolumeScatter', {'Color': color, 'Density': density, 'Anisotropy': forward}).outputs[0], o.inputs['Volume']); return box(at, size, m)
def fbm(X, Y, scale, octaves=5, seed=0, ridge=False):
    """Value noise on arrays, fast enough for millions of points."""
    rng = np.random.default_rng(seed); out = np.zeros_like(X); a = 1; total = 0
    for _ in range(octaves):
        T = rng.random((256, 256)); x, y = X * scale + 91.7, Y * scale + 37.3; i, j = np.floor(x).astype(int), np.floor(y).astype(int); u, v = x - i, y - j
        u, v = u ** 3 * (u * (u * 6 - 15) + 10), v ** 3 * (v * (v * 6 - 15) + 10); g = lambda p, q: T[q & 255, p & 255]
        k = (g(i, j) * (1 - u) + g(i + 1, j) * u) * (1 - v) + (g(i, j + 1) * (1 - u) + g(i + 1, j + 1) * u) * v
        out += a * ((1 - abs(2 * k - 1)) ** 2 if ridge else k); total += a; a *= .5; scale *= 2.03
    return out / total
def mix(a, b, t): return tuple(x * (1 - t) + y * t for x, y in zip(a, b))
def dim(c, k): return tuple(x * k for x in c[:3]) + (1,)

def phone(at, rot, picture, scale=1, size=(.0766, .163, .0078)):
    """A plain phone, lying on its back before it is turned. Its screen is a gradient around the star."""
    bpy.ops.object.empty_add(location=at, rotation=rot); e = bpy.context.object; w, h, t = (x * scale for x in size); parts = []
    def slab(z, sx, sy, sz, r, m, soft):
        bpy.ops.mesh.primitive_plane_add(size=1); ob = bpy.context.object; ob.scale = (sx, sy, 1); bpy.ops.object.transform_apply()
        bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.bevel(offset=r, segments=24, affect='VERTICES'); bpy.ops.object.mode_set(mode='OBJECT')
        if sz: x = ob.modifiers.new('s', 'SOLIDIFY'); x.thickness = sz; x.offset = 0
        ob.location.z = z; add(ob, m, bevel=soft); ob.parent = e; return ob
    r = .0125 * scale * w / (.0766 * scale)
    slab(0, w, h, t, r, surface((.05, .05, .06, 1), .28, 1), t * .28)
    slab(t * .5 + .00005 * scale, w * .955, h * .979, 0, r * .86, surface((.002, .002, .003, 1), .08), 0)
    slab(t * .5 + .00012 * scale, w * .925, h * .965, 0, r * .72, picture, 0); return e
def screen_picture(power, cast=None, up=.42, wide=.465):
    """The picture on every screen: the star over a dark horizon, in the brand's dusk."""
    m, n, o = material(); g = n('SeparateXYZ', {'Vector': n('TexCoord').outputs['Generated']}).outputs
    x = n.math('MULTIPLY', n.math('SUBTRACT', g['X'], .5), wide); y = n.math('SUBTRACT', g['Y'], up)
    d = n.math('SQRT', n.math('ADD', n.math('MULTIPLY', x, x), n.math('MULTIPLY', y, y)))
    c = n.ramp(d, [(0, (1, .86, .72, 1)), (.040, (1, .80, .60, 1)), (.047, (1, .33, .08, 1)), (.12, dim((.95, .16, .32, 1), .55)), (.27, dim(VIOLET, .16)), (.6, dim(INDIGO, .035))])
    land = n.math('GREATER_THAN', y, n.math('ADD', -.135, n.math('ADD', n.math('MULTIPLY', n.math('SINE', n.math('ADD', n.math('MULTIPLY', x, 7.5), .9)), .022), n.math('MULTIPLY', n.math('SINE', n.math('MULTIPLY', x, 17)), .008)))); c = n('Mix', {'Factor': n.math('SUBTRACT', 1, land), 'A': c, 'B': dim(VIOLET, .022)}, data_type='RGBA').outputs[2]
    s = power
    if cast is not None: s = n.math('ADD', n.math('MULTIPLY', n('LightPath').outputs['Is Camera Ray'], power - cast), cast)
    n.t.links.new(n('Emission', {'Color': c, 'Strength': s}).outputs[0], o.inputs[0]); return m
def chair(at, turn, m, s=1):
    bpy.ops.object.empty_add(location=at, rotation=(0, 0, turn)); e = bpy.context.object
    for p, z in [((0, 0, .45), (.44, .44, .035)), ((0, -.205, .73), (.40, .025, .22))] + [((x, y, .22 if y > 0 else .42), (.032, .032, .44 if y > 0 else .84)) for x in (-.2, .2) for y in (-.205, .205)]:
        ob = box(tuple(c * s for c in p), tuple(c * s for c in z), m, .006 * s); ob.parent = e

# ---------------------------------------------------------------- the ten scenes
def chair_by_the_water():
    k = 15 / 697; stone = surface((.085, .08, .1, 1), .62, grain=.45, bump=(1.6, .5, .12), scale=.25)
    for x in (-190, 190): box((x * k, 0, 7.5), (88 * k, 1.9, 15), stone, .05)
    ball((0, 0, 348.5 * k), 82 * k, starlight(1.5, 40)); area((-26, -30, 20), (-3, 0, 7), 10, 9000, (.42, .40, 1)); area((30, -24, 24), (4, 0, 8), 10, 5000, (.62, .38, 1))
    m, n, o = material(); at = n('TexCoord').outputs['Object']; v = n('Mapping', {'Vector': at, 'Scale': (.5, 1.5, 1)}).outputs[0]
    w = n('TexNoise', {'Vector': v, 'Scale': 1.3, 'Detail': 5, 'Roughness': .55}).outputs['Fac']; b = n('Bump', {'Height': w, 'Strength': .33, 'Distance': .09}).outputs[0]
    n.t.links.new(n('BsdfPrincipled', {'Base Color': (.004, .005, .01, 1), 'Roughness': .045, 'IOR': 1.45, 'Normal': b}).outputs[0], o.inputs[0])
    bpy.ops.mesh.primitive_plane_add(size=1600); add(bpy.context.object, m)
    box((0, -15.5, .02), (3.2, 21, .16), surface((.05, .048, .055, 1), .55, grain=.4, bump=(6, .3, .02)), .02)
    chair((0, -9.6, .1), 0, surface((.012, .011, .014, 1), .4), 1.25)
    sky([(0, dim(mix(VIOLET, ROSE, .5), .055)), (.1, dim(VIOLET, .025)), (.4, dim(INDIGO, .007)), (1, NIGHT)], 1)
    haze((0, 24, 14), (160, 60, 30), .006); camera((0, -41, 2.4), (0, 0, 2.4), 44, (0, .205))

def phone_in_the_sand():
    def dunes(X, Y):
        big = 1.5 * fbm(X, Y, .22, 3, 4) + .5 * fbm(X, Y, .6, 3, 9); wind = Y * 1 + .22 * X + 1.5 * fbm(X, Y, .5, 3, 2)
        p = (wind * 7.2) % 1; ridge = np.where(p < .72, p / .72, (1 - p) / .28); ridge = ridge * ridge * (3 - 2 * ridge)
        near = np.exp(-((X - .0) ** 2 + (Y - .06) ** 2) / .055); amp = .018 * (.45 + .9 * fbm(X, Y, .9, 2, 5))
        return (big - 1.0) * np.clip((Y + 1.2) / 6, 0, 1) * 1.5 + ridge * amp * (1 - .55 * near) + .055 * near - .035
    m, n, o = material(); at = n('TexCoord').outputs['Object']; t = n('TexNoise', {'Vector': at, 'Scale': 420, 'Detail': 3}).outputs['Fac']
    c = n.ramp(t, [(.3, (.42, .17, .10, 1)), (.72, (.80, .40, .25, 1))])
    n.t.links.new(n('BsdfPrincipled', {'Base Color': c, 'Roughness': .85, 'Specular IOR Level': .2, 'Normal': n('Bump', {'Height': t, 'Strength': .45, 'Distance': .003}).outputs[0]}).outputs[0], o.inputs[0])
    grid((-2.2, 2.2), (-1.6, 2.6), 1700, 1700, dunes, m); far = grid((-60, 60), (2.55, 90), 900, 900, lambda X, Y: dunes(X, Y) + 3.2 * (fbm(X, Y, .05, 4, 7) - .42) * np.clip((Y - 2.55) / 25, 0, 1), m)
    phone((0, .06, .33), (math.radians(82), math.radians(-7), math.radians(-14)), screen_picture(2.6, 7), 5, (.0766, .158, .0075))
    sky([(0, (1, .42, .25, 1)), (.10, (.92, .27, .32, 1)), (.28, (.42, .17, .52, 1)), (.6, (.10, .08, .42, 1)), (1, (.05, .05, .3, 1))], .8)
    sun((.36, 1, -.42), 4.6, (1, .56, .33), .012); camera((.08, -2.55, .62), (0, .06, .56), 58, (0, .13), (0, 0, .4), 5.6)

def stick_like_a_planet():
    rubber = surface((.014, .013, .017, 1), .44, grain=.3, scale=60, bump=(900, .22, .0001), coat=.1); shell = surface((.02, .019, .026, 1), .5, bump=(1600, .12, .00005))
    # the profile of the stick, turned around its axis; millimetres
    pts = [(0, 1.25), (3.2, 1.3), (5.2, 1.62), (6.6, 2.25), (7.5, 2.9), (8.2, 3.12), (8.9, 2.95), (9.35, 2.35), (9.45, 1.5), (9.3, .7), (8.7, .1), (7.4, -.3), (5.4, -.7), (4.4, -1.6), (4.1, -7)]
    c = bpy.data.curves.new('p', 'CURVE'); c.dimensions = '3D'; s = c.splines.new('NURBS'); s.points.add(len(pts) - 1); s.use_endpoint_u = True; s.order_u = 3; s.resolution_u = 10
    for p, (r, z) in zip(s.points, pts): p.co = (r, 0, z, 1)
    ob = bpy.data.objects.new('p', c); bpy.context.collection.objects.link(ob); bpy.context.view_layer.objects.active = ob; ob.select_set(True); bpy.ops.object.convert(target='MESH'); ob = bpy.context.object
    x = ob.modifiers.new('r', 'SCREW'); x.steps = x.render_steps = 720; x.use_merge_vertices = True; x.use_normal_calculate = True; bpy.ops.object.modifier_apply(modifier='r')
    co = np.empty(len(ob.data.vertices) * 3, 'f'); ob.data.vertices.foreach_get('co', co); co = co.reshape(-1, 3); R = np.hypot(co[:, 0], co[:, 1]); A = np.arctan2(co[:, 1], co[:, 0])
    rim = np.exp(-((R - 9.3) / .55) ** 2) * (co[:, 2] > .2); saw = np.clip(np.cos(A * 72) * 1.8, -1, 1); k = 1 - rim * .021 * (saw < 0) * abs(saw); co[:, 0] *= k; co[:, 1] *= k
    ob.data.vertices.foreach_set('co', co.ravel()); ob.data.update(); add(ob, rubber, True); ob.rotation_euler = (math.radians(-7), math.radians(5), 0)
    for r, z, t in ((13.2, -4.4, .9), (12.2, -5.1, .5)): bpy.ops.mesh.primitive_torus_add(major_radius=r, minor_radius=t, location=(0, 0, z), major_segments=256, minor_segments=32); add(bpy.context.object, shell, True)
    rod((0, 0, -8), 12.4, 3, surface((.004, .004, .005, 1), .5)); 
    grid((-70, 70), (-30, 90), 800, 800, lambda X, Y: np.where(np.hypot(X, Y) < 13.2, -30, -4.6 - .0035 * (np.maximum(np.hypot(X, Y) - 13, 0)) ** 2), shell)
    ball((6.6, 17, 8.6), 2.3, starlight(1.7, 260)); area((-34, 14, 24), (0, 0, 0), 18, 26000, (.55, .25, 1)); area((38, 14, 16), (0, 0, 2), 14, 20000, (.3, .32, 1)); area((-6, -40, 40), (0, 0, 0), 30, 9000, (.6, .55, 1))
    sky([(0, dim(VIOLET, .02)), (.3, dim(INDIGO, .006)), (1, NIGHT)]); camera((4, -62, 27), (0, 0, 1.2), 62, (0, .14), (0, -8.6, 2.6), .11)

def light_behind_the_door():
    wall = surface((.13, .12, .16, 1), .8, grain=.18, bump=(9, .12, .01)); trim = surface((.10, .092, .125, 1), .5)
    m, n, o = material(); at = n('TexCoord').outputs['Object']; br = n('TexBrick', {'Vector': n('Mapping', {'Vector': at, 'Rotation': (0, 0, math.pi / 2)}).outputs[0], 'Color1': (.075, .045, .035, 1), 'Color2': (.12, .07, .05, 1), 'Mortar': (.006, .004, .004, 1), 'Scale': 1, 'Mortar Size': .0022, 'Brick Width': 1.9, 'Row Height': .14}, offset=.37)
    g = n('TexNoise', {'Vector': n('Mapping', {'Vector': at, 'Scale': (22, 1.4, 1)}).outputs[0], 'Scale': 3, 'Detail': 8}).outputs['Fac']
    col = n('Mix', {'Factor': .5, 'A': br.outputs['Color'], 'B': n.ramp(g, [(.3, (.25, .25, .25, 1)), (.7, (1, 1, 1, 1))])}, data_type='RGBA', blend_type='MULTIPLY').outputs[2]
    n.t.links.new(n('BsdfPrincipled', {'Base Color': col, 'Roughness': n.ramp(g, [(.3, .2), (.7, .38)]), 'Normal': n('Bump', {'Height': n.math('ADD', n.math('MULTIPLY', g, .15), n.math('SUBTRACT', 1, br.outputs['Fac'])), 'Strength': .4, 'Distance': .004}).outputs[0]}).outputs[0], o.inputs[0])
    box((0, 0, -.05), (24, 16, .1), m); w, h = .98, 2.35
    for s in (-1, 1): box((s * (w / 2 + 5), 2, 5), (10, .16, 10), wall); box((s * (w / 2 + .045), 1.9, h / 2), (.09, .06, h), trim, .008); box((s * (w / 2 + 5.09), 1.9, .07), (10, .03, .14), trim, .006)
    box((0, 2, h + 4), (w, .16, 8), wall); box((0, 1.9, h + .045), (w + .18, .06, .09), trim, .008); box((0, 5, 4.05), (9, 5.8, .1), wall); box((0, 8, 2), (9, .1, 4), surface((.5, .4, .36, 1), .9))
    a = math.radians(74); hx = w / 2; d = box((hx - math.cos(a) * w / 2, 2.06 + math.sin(a) * w / 2, h / 2), (w, .045, h - .01), surface((.16, .145, .19, 1), .42), .004, (0, 0, -a))
    ball((-.08, 5.1, 1.35), .23, starlight(1.6, 150)); sky([(0, dim(INDIGO, .03)), (1, dim(INDIGO, .03))]); area((-2.6, -6, 5.5), (-.3, 2, 2.2), 3, 600, (.27, .21, 1))
    haze((0, 1, 1.92), (4.1, 13, 3.84), .016, forward=.35); camera((-.75, -4.3, 1.15), (-.2, 2, 1.15), 40, (0, .15))

def line_over_the_mountains():
    H = lambda X, Y: 27 * fbm(X, Y, .024, 9, 11, True) ** 1.75 * np.clip((Y + 34) / 60, .1, 1) * (1 - .86 * np.exp(-(((X + 3 * np.sin(Y * .05)) / 10) ** 2) * np.clip(1.5 - Y / 110, 0, 1)))
    m, n, o = material(); ge = n('NewGeometry'); up = n('SeparateXYZ', {'Vector': ge.outputs['Normal']}).outputs['Z']; at = ge.outputs['Position']
    t = n('TexNoise', {'Vector': at, 'Scale': .9, 'Detail': 12, 'Roughness': .7}).outputs['Fac']; snow = n.ramp(n.math('ADD', up, n.math('MULTIPLY', n.math('SUBTRACT', t, .5), .5)), [(.66, 0.0), (.78, 1.0)])
    c = n('Mix', {'Factor': snow, 'A': (.025, .024, .034, 1), 'B': (.62, .63, .74, 1)}, data_type='RGBA').outputs[2]
    n.t.links.new(n('BsdfPrincipled', {'Base Color': c, 'Roughness': .75, 'Normal': n('Bump', {'Height': t, 'Strength': .7, 'Distance': .35}).outputs[0]}).outputs[0], o.inputs[0])
    grid((-85, 85), (-40, 150), 2000, 2200, H, m); one = lambda x, y: float(H(np.array([[x]], float), np.array([[y]], float))[0, 0])
    P = []; 
    for i in range(500):
        u = i / 499; y = -23 + u * 135; x = 1.5 + 13 * math.sin(u * 5.1 + .2) * (.35 + .75 * u) - 2 * u; P.append((x, y, one(x, y)))
    z = np.array([p[2] for p in P]); z = np.maximum(np.convolve(np.pad(z, 30, 'edge'), np.ones(61) / 61, 'valid'), z) + .5
    for _ in range(3): z = np.convolve(np.pad(z, 22, 'edge'), np.ones(45) / 45, 'valid')
    z = z + 1.3
    P = [(p[0], p[1], float(q) + 5 * max(0, i / 499 - .8) / .2) for i, (p, q) in enumerate(zip(P, z))]; line(P, .075, glow(mix(EMBER, (1, .8, .6, 1), .35), 5, 26), [1 + 1.6 * i / 499 for i in range(500)])
    ball(P[0], .42, starlight(1.8, 40)); ball(P[-1], 2.1, starlight(1.8, 110))
    sky([(0, dim(mix(ROSE, VIOLET, .5), .13)), (.13, dim(VIOLET, .05)), (.45, dim(INDIGO, .02)), (1, dim(INDIGO, .006))]); sun((.8, .25, -.42), .5, (.42, .45, 1), .03)
    haze((0, 60, 9), (190, 210, 22), .0042, forward=.2); camera((0, -58, 22), (0, 28, 6.5), 41, (0, .12))

def wall_with_a_keyhole():
    k = 1.0; wall = surface((.60, .565, .60, 1), .85, grain=.13, scale=.5, bump=(3.2, .3, .03)); w = box((0, 0, 12.9), (40, 1.3, 26), wall)
    th = [math.radians(-64 + (308 * i / 96)) for i in range(97)]; q = [(.95 * math.cos(t), 4.3 + .95 * math.sin(t)) for t in th] + [(-.92, -.3), (.92, -.3)]; N = len(q)
    me = bpy.data.meshes.new('t'); me.from_pydata([(x, y, z) for y in (-2, 2) for x, z in q], [], [tuple(range(N)), tuple(range(2 * N - 1, N - 1, -1))] + [(i, i + N, (i + 1) % N + N, (i + 1) % N) for i in range(N)]); c = bpy.data.objects.new('t', me); bpy.context.collection.objects.link(c)
    bpy.context.view_layer.objects.active = c; bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.normals_make_consistent(inside=False); bpy.ops.object.mode_set(mode='OBJECT')
    x = w.modifiers.new('c', 'BOOLEAN'); x.operation = 'DIFFERENCE'; x.object = c; x.solver = 'EXACT'; c.hide_render = True
    x = w.modifiers.new('b', 'BEVEL'); x.width = .02; x.segments = 3; x.limit_method = 'ANGLE'
    box((0, 0, -.1), (60, 60, .2), surface((.52, .48, .53, 1), .5, grain=.15, scale=.6, bump=(5, .15, .02)))
    ball((-.95, 9, 4.25), 1.0, starlight(1.7, 60)); m, n, o = material(); z = n('SeparateXYZ', {'Vector': n('TexCoord').outputs['Window']}).outputs['Y']; n.t.links.new(n('Emission', {'Color': n.ramp(z, [(.2, (1, .22, .08, 1)), (.62, (.75, .10, .30, 1))]), 'Strength': .42}).outputs[0], o.inputs[0]); bpy.ops.mesh.primitive_plane_add(size=60, location=(0, 22, 0), rotation=(math.pi / 2, 0, 0)); add(bpy.context.object, m); bpy.context.object.visible_shadow = False
    sun((.05, -.86, -.62), 9, (1, .42, .2), .008)
    chair((.2, -3.6, 0), math.radians(200), surface((.03, .025, .04, 1), .45), 1.08)
    sky([(0, dim(VIOLET, .05)), (1, dim(INDIGO, .045))]); area((-9, -16, 13), (0, 0, 3), 12, 900, (.42, .36, 1)); haze((0, -4, 6), (17.8, 9, 13), .010, forward=.6); camera((-1.6, -17, 2.3), (-.3, 0, 2.3), 41, (0, .13))

def threads_through_a_gap():
    random.seed(8); cols = [EMBER, mix(EMBER, ROSE, .5), ROSE, mix(ROSE, VIOLET, .5), VIOLET, INDIGO]; mats = [glow(c, 1.25, 3) for c in cols]; hot = glow((1, .82, .66, 1), 4, 8); N = 460
    for i in range(N):
        a = (i + .5) / N; th = i * 2.39996; r = math.sqrt(a); X, Y = r * math.cos(th) * 2.45, r * math.sin(th) * 1.3; tw = .9 * math.sin(i); P = []; R = []
        for j in range(150):
            z = -7.6 + 15.2 * j / 149; s = abs(z) / 6.2; open_ = .032 + .968 * (s ** 1.75 * (1.15 - .15 * s)); q = tw * (s ** 2) * .16 + z * .09
            x, y = X * open_, Y * open_; P.append((x * math.cos(q) - y * math.sin(q) + .05 * math.sin(z * 1.4 + i) * s, x * math.sin(q) + y * math.cos(q), z)); R.append(.62 + .5 * s)
        f = (X / 2.45 + 1) / 2; line(P, .0078, hot if i % 23 == 0 else mats[min(5, max(0, int(f * 6 + random.uniform(-.6, .6))))], R)
    metal = surface((.05, .048, .06, 1), .2, 1, bump=(2, .05, .02))
    for s in (-1, 1): box((s * 3.42, 0, 0), (6.1, 1.5, .62), metal, .05)
    sky([(0, dim(INDIGO, .01)), (1, NIGHT)]); area((-5, -6, 6), (-3, 0, 0), 5, 1500, (.5, .3, 1)); area((6, -6, -6), (3, 0, 0), 5, 1300, (.35, .35, 1)); area((0, -9, 1), (0, 0, 0), 9, 500, (.6, .5, 1), .5); camera((0, -17.5, 0), (0, 0, 0), 52, (0, .02), (0, 0, 0), .5)

def screens_around_a_star():
    ground = surface((.018, .017, .024, 1), .11, bump=(1.1, .05, .02)); box((0, 0, -.05), (80, 80, .1), ground); back = surface((.03, .03, .036, 1), .3, .9, bump=(200, .02, .001))
    def slab(x, y, w, h, turn, lift=0):
        bpy.ops.object.empty_add(location=(x, y, lift), rotation=(math.radians(90), 0, turn)); e = bpy.context.object
        ob = box((0, h / 2, 0), (w, h, .07), back, .02); ob.parent = e
        bpy.ops.mesh.primitive_plane_add(size=1, location=(0, h / 2, .0365)); p = bpy.context.object; p.scale = (w - .1, h - .1, 1); p.data.materials.append(screen_picture(2.4, 6, .46, w / h)); p.parent = e
    slab(0, 5.2, 6.9, 3.9, 0, .25); slab(-2.2, 1.7, 2.8, 1.85, math.radians(33), .02); slab(2.3, .9, 1.6, 2.2, math.radians(-30), .02); slab(-.35, -1.75, .66, 1.38, math.radians(13), .02)
    sky([(0, dim(VIOLET, .028)), (.3, dim(INDIGO, .012)), (1, NIGHT)]); area((-7, -5, 7), (0, 1, 1), 5, 900, VIOLET); area((8, -3, 6), (0, 1, 1), 4, 700, INDIGO)
    haze((0, 0, 4), (30, 24, 8), .008); camera((0, -11.2, 3.3), (0, 1.2, 1.55), 45, (0, .13))

def boulder_on_a_phone():
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=8, radius=1); ob = bpy.context.object; V = np.empty(len(ob.data.vertices) * 3, 'f'); ob.data.vertices.foreach_get('co', V); V = V.reshape(-1, 3)
    rng = np.random.default_rng(5); D = rng.normal(size=(34, 3)); D /= np.linalg.norm(D, axis=1)[:, None]; cut = rng.uniform(.74, .97, 34); r = np.ones(len(V))
    for d, c in zip(D, cut): p = V @ d; r = np.minimum(r, np.where(p > .05, c / np.maximum(p, .05), 9))
    V *= r[:, None]; V *= (1.02, .92, 1.12); f = np.array([noise.fractal(Vector(v) * 2.3, 1.0, 2.0, 8) for v in V]); V *= (1 + .035 * f)[:, None]
    ob.data.vertices.foreach_set('co', V.astype('f').ravel()); ob.data.update(); ob.data.shade_smooth()
    m, n, o = material(); at = n('TexCoord').outputs['Object']; warp = n('TexNoise', {'Vector': at, 'Scale': 2.2, 'Detail': 6}).outputs['Color']
    v = n('VectorMath', {0: at, 1: n('VectorMath', {0: warp, 'Scale': .42}, operation='SCALE').outputs[0]}, operation='ADD').outputs[0]; e = n('TexVoronoi', {'Vector': v, 'Scale': 1.15}, feature='DISTANCE_TO_EDGE').outputs['Distance']
    t = n('TexNoise', {'Vector': at, 'Scale': 7, 'Detail': 13, 'Roughness': .68}).outputs['Fac']; crack = n.ramp(e, [(0, 1.0), (.011, 1.0), (.02, 0.0)]); body = n('BsdfPrincipled', {'Base Color': n.ramp(t, [(.3, (.028, .026, .034, 1)), (.72, (.16, .145, .17, 1))]), 'Roughness': .82, 'Normal': n('Bump', {'Height': n.math('ADD', t, n.math('MULTIPLY', crack, -.6)), 'Strength': .85, 'Distance': .055}).outputs[0]}).outputs[0]
    z = n('SeparateXYZ', {'Vector': at}).outputs['Z']; lamp = n('Emission', {'Color': n.ramp(n.math('ADD', n.math('MULTIPLY', z, .45), .5), [(.05, EMBER), (.5, mix(EMBER, ROSE, .5)), (.95, VIOLET)]), 'Strength': 2.6}).outputs[0]
    n.t.links.new(n('MixShader', {0: crack, 1: body, 2: lamp}).outputs[0], o.inputs[0]); ob.data.materials.append(m)
    ob.rotation_euler = (.2, .1, .5); bpy.context.view_layer.update(); low = min((ob.matrix_world @ v.co).z for v in ob.data.vertices)
    phone((0, 0, .9), (0, 0, 0), surface((.002, .002, .003, 1), .05), 1); 
    for c in list(bpy.data.objects):
        if c.type == 'EMPTY': c.scale = (13.5, 8.4, 9); c.rotation_euler = (0, 0, math.radians(90))
    top = .9 + .0039 * 9; ob.location = (.0, 0, top - low - .012)
    bpy.ops.mesh.primitive_cone_add(radius1=.17, radius2=.012, depth=.87, location=(0, 0, .43), vertices=128); add(bpy.context.object, surface((.55, .5, .56, 1), .6), True)
    G = lambda X, Y: np.where(Y > 2, 2.6 - np.sqrt(np.maximum(2.6 ** 2 - np.clip(Y - 2, 0, 2.6) ** 2, 0)) + np.where(Y > 4.6, (Y - 4.6) * 40, 0), 0)
    grid((-16, 16), (-10, 4.9), 60, 900, G, surface((.84, .58, .60, 1), .75)); sky([(0, (.50, .22, .30, 1)), (1, (.34, .24, .62, 1))], .8)
    area((-5, -3.5, 6.5), (0, 0, 1.6), 2.4, 640, (1, .72, .56)); area((6, 1, 3.4), (0, 0, 1.6), 3, 260, VIOLET); camera((0, -8.6, 1.75), (0, 0, 1.6), 56, (0, .13), (0, -.9, 1.9), 4)

def evening_and_morning():
    R = 10; m, n, o = material(); at = n('TexCoord').outputs['Object']; w = n('TexNoise', {'Vector': at, 'Scale': .22, 'Detail': 6}).outputs['Color']
    v = n('Mapping', {'Vector': n('VectorMath', {0: at, 1: n('VectorMath', {0: w, 'Scale': 5.5}, operation='SCALE').outputs[0]}, operation='ADD').outputs[0], 'Scale': (.16, .16, .62)}).outputs[0]
    t = n('TexNoise', {'Vector': v, 'Scale': 1.7, 'Detail': 13, 'Roughness': .6}).outputs['Fac']; c = n.ramp(t, [(.32, (.09, .035, .08, 1)), (.5, (.44, .17, .17, 1)), (.68, (.95, .55, .36, 1))])
    n.t.links.new(n('BsdfPrincipled', {'Base Color': c, 'Roughness': .9, 'Specular IOR Level': .1, 'Normal': n('Bump', {'Height': t, 'Strength': .5, 'Distance': .2}).outputs[0]}).outputs[0], o.inputs[0]); ball((0, 0, 0), R, m)
    m, n, o = material(); lw = n('LayerWeight', {'Blend': .5}).outputs['Facing']; pos = n('SeparateXYZ', {'Vector': n('NewGeometry').outputs['Normal']}).outputs; lit = n.ramp(n.math('ADD', n.math('MULTIPLY', pos['X'], .5), .5), [(.42, 0.0), (.9, 1.0)])
    rim = n.math('MULTIPLY', n.ramp(lw, [(.0, 0.0), (.16, 0.0), (.72, .75), (.93, 0.0)]), lit)
    n.t.links.new(n('AddShader', {0: n('BsdfTransparent').outputs[0], 1: n('Emission', {'Color': mix(ROSE, EMBER, .55), 'Strength': n.math('MULTIPLY', rim, .5)}).outputs[0]}).outputs[0], o.inputs[0]); a = ball((0, 0, 0), R * 1.022, m); a.visible_shadow = False
    sun((-.93, .42, -.22), 5.6, (1, .70, .5), .03)
    def spot(lon, lat, r=R): a, b = math.radians(lon), math.radians(lat); return Vector((r * math.cos(b) * math.sin(a), -r * math.cos(b) * math.cos(a), r * math.sin(b)))
    A, B = spot(-34, 13), spot(37, 31); P = []
    for i in range(200):
        u = i / 199; q = A.normalized().slerp(B.normalized(), u); P.append(tuple(q * (R * 1.004 + 2.1 * math.sin(math.pi * u))))
    line(P, .026, glow((1, .72, .5, 1), 5, 1.5)).visible_shadow = False
    for q in (A, B): ball(q, .2, starlight(2.4, 14)).visible_shadow = False
    area((-30, -26, 6), (0, 0, 0), 14, 2600, (.25, .28, 1)); random.seed(3)
    sm = [glow(c, s, 0) for c, s in ((LIGHT, 1.1), (mix(LIGHT, ROSE, .3), .5), (mix(LIGHT, INDIGO, .4), .28))]
    for i in range(420):
        x, z = random.uniform(-60, 60), random.uniform(-60, 90); bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=random.choice((.03, .045, .07)), location=(x, 95, z)); bpy.context.object.data.materials.append(sm[i % 3])
    sky([(0, dim(NIGHT, .5)), (1, dim(NIGHT, .5))]); camera((0, -46, 0), (0, 0, 0), 60, (.0, .215))

SCENES = [chair_by_the_water, phone_in_the_sand, stick_like_a_planet, light_behind_the_door, line_over_the_mountains, wall_with_a_keyhole, threads_through_a_gap, screens_around_a_star, boulder_on_a_phone, evening_and_morning]
def render(i):
    bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene; t = time.time(); SCENES[i - 1]()
    p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    s.render.engine = 'CYCLES'; c = s.cycles; c.device = 'GPU'; c.samples = SAMPLES; c.use_adaptive_sampling = True; c.adaptive_threshold = .012; c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.max_bounces = 8; c.volume_bounces = 1; c.sample_clamp_indirect = 6; c.blur_glossy = .5
    s.render.resolution_x = WIDTH; s.render.resolution_y = round(WIDTH * 3508 / 2480); s.view_settings.view_transform = 'AgX'; s.view_settings.look = 'AgX - Medium High Contrast'
    s.render.image_settings.file_format = 'PNG'; s.render.image_settings.color_depth = '8'; s.render.dither_intensity = 1; s.render.image_settings.color_mode = 'RGB'; s.render.filepath = f'{OUT}/{i:02d}.png'; bpy.ops.render.render(write_still=True); print(f'DONE {i:02d} {time.time() - t:.0f}s', flush=True)
for n in NAMES: render(int(n))
