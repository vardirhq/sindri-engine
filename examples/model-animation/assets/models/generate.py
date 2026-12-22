"""Regenerate hiker.glb: one skinned figure and its clips, standard library only.

The figure is 1.6 units tall, stands on the origin and faces +Z, as glTF
characters do. Every part is a rounded tube of rings; a ring at an elbow or a
knee belongs half to each bone, which is what bends the skin there.
"""
import json
import math
from pathlib import Path
import struct

SIDES = 10
# Name, parent, and where it sits in the model while at rest.
BONES = [
    ('hips', None, (0, 0.80, 0)),
    ('chest', 'hips', (0, 0.98, 0)),
    ('head', 'chest', (0, 1.27, 0)),
    ('arm_l', 'chest', (0.23, 1.20, 0)),
    ('hand_l', 'arm_l', (0.23, 0.95, 0)),
    ('arm_r', 'chest', (-0.23, 1.20, 0)),
    ('hand_r', 'arm_r', (-0.23, 0.95, 0)),
    ('leg_l', 'hips', (0.10, 0.76, 0)),
    ('shin_l', 'leg_l', (0.10, 0.42, 0)),
    ('leg_r', 'hips', (-0.10, 0.76, 0)),
    ('shin_r', 'leg_r', (-0.10, 0.42, 0)),
]
INDEX = {name: at for at, (name, _, _) in enumerate(BONES)}
REST = {name: place for name, _, place in BONES}
MATERIALS = {
    'skin': (0.76, 0.46, 0.30),
    'jacket': (0.05, 0.36, 0.38),
    'trousers': (0.07, 0.09, 0.20),
    'boots': (0.20, 0.09, 0.04),
    'pack': (0.78, 0.22, 0.05),
    'dark': (0.03, 0.02, 0.02),
}
parts = {name: ([], [], [], []) for name in MATERIALS}


def tube(material, rings):
    """Skins rings of (centre, half width, half depth, {bone: share})."""
    first, last = rings[0], rings[-1]
    rings = [(first[0], 0, 0, first[3]), *rings, (last[0], 0, 0, last[3])]
    points = [[(c[0] + w * math.cos(a), c[1], c[2] + d * math.sin(a))
               for a in (math.tau * side / SIDES for side in range(SIDES))]
              for c, w, d, _ in rings]
    normals = [[[0.0, 0.0, 0.0] for _ in range(SIDES)] for _ in rings]
    faces = []
    for row in range(len(rings) - 1):
        for side in range(SIDES):
            after = (side + 1) % SIDES
            quad = [(row, side), (row + 1, side), (row + 1, after), (row, after)]
            # An end ring is one point, so half of each quad there is nothing.
            faces += [face for face in (quad[:3], [quad[0], *quad[2:]])
                      if len({points[r][s] for r, s in face}) == 3]
    for face in faces:
        a, b, c = (points[r][s] for r, s in face)
        u = [b[i] - a[i] for i in range(3)]
        v = [c[i] - a[i] for i in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        for r, s in face:
            for i in range(3):
                normals[r][s][i] += n[i]
    # The points of an end ring are one point, so they share one normal.
    for row in (0, -1):
        total = [sum(n[i] for n in normals[row]) for i in range(3)]
        normals[row] = [total] * SIDES
    out_points, out_normals, out_bones, out_faces = parts[material]
    base = len(out_points)
    for row, (_, _, _, shares) in enumerate(rings):
        pairs = [(INDEX[name], share) for name, share in shares.items()]
        pairs += [(0, 0.0)] * (4 - len(pairs))
        for side in range(SIDES):
            n = normals[row][side]
            length = math.sqrt(sum(part * part for part in n))
            out_points.append(points[row][side])
            out_normals.append(tuple(part / length for part in n))
            out_bones.append(pairs)
    out_faces += [base + r * SIDES + s for face in faces for r, s in face]


def blob(material, centre, half, bone):
    """A rounded lump on one bone."""
    x, y, z = centre
    tube(material, [((x, y + half[1] * math.sin(a), z), half[0] * math.cos(a),
                     half[2] * math.cos(a), {bone: 1.0})
                    for a in (math.radians(d) for d in (-78, -50, -20, 20, 50, 78))])


tube('jacket', [
    ((0, 0.74, 0), 0.13, 0.09, {'hips': 1}), ((0, 0.78, 0), 0.17, 0.12, {'hips': 1}),
    ((0, 0.92, 0), 0.16, 0.11, {'hips': .5, 'chest': .5}),
    ((0, 1.08, 0), 0.19, 0.13, {'chest': 1}), ((0, 1.20, 0), 0.19, 0.12, {'chest': 1}),
    ((0, 1.27, 0), 0.09, 0.07, {'chest': 1}),
])
tube('skin', [((0, 1.24, 0), 0.05, 0.05, {'chest': 1}), ((0, 1.33, 0), 0.05, 0.05, {'head': 1})])
blob('skin', (0, 1.42, 0.01), (0.125, 0.145, 0.125), 'head')
blob('dark', (0, 1.50, -0.025), (0.14, 0.11, 0.135), 'head')
for side in (-1, 1):
    blob('dark', (side * 0.045, 1.42, 0.13), (0.014, 0.022, 0.012), 'head')
blob('pack', (0, 1.08, -0.18), (0.14, 0.17, 0.09), 'chest')
for name, x in (('l', 0.23), ('r', -0.23)):
    arm, hand = {f'arm_{name}': 1}, {f'hand_{name}': 1}
    elbow = {f'arm_{name}': .5, f'hand_{name}': .5}
    tube('jacket', [
        ((x, 1.25, 0), 0.035, 0.04, arm), ((x, 1.21, 0), 0.06, 0.065, arm),
        ((x, 1.05, 0), 0.052, 0.055, arm), ((x, 0.95, 0), 0.05, 0.05, elbow),
        ((x, 0.85, 0), 0.046, 0.046, hand), ((x, 0.74, 0), 0.046, 0.046, hand),
    ])
    blob('skin', (x, 0.70, 0), (0.042, 0.06, 0.045), f'hand_{name}')
for name, x in (('l', 0.10), ('r', -0.10)):
    leg, shin = {f'leg_{name}': 1}, {f'shin_{name}': 1}
    knee = {f'leg_{name}': .5, f'shin_{name}': .5}
    tube('trousers', [
        ((x, 0.82, 0), 0.06, 0.07, leg), ((x, 0.74, 0), 0.085, 0.095, leg),
        ((x, 0.54, 0), 0.07, 0.078, leg), ((x, 0.42, 0), 0.062, 0.068, knee),
        ((x, 0.30, 0), 0.058, 0.062, shin), ((x, 0.14, 0), 0.055, 0.058, shin),
    ])
    tube('boots', [
        ((x, 0.0, 0.04), 0.06, 0.12, shin), ((x, 0.06, 0.035), 0.062, 0.115, shin),
        ((x, 0.10, 0.0), 0.06, 0.07, shin), ((x, 0.20, 0.0), 0.064, 0.068, shin),
    ])

binary = bytearray()
views, accessors = [], []


def accessor(data, count, component, kind, **extra):
    binary.extend(b'\0' * (-len(binary) % 4))
    views.append({'buffer': 0, 'byteOffset': len(binary), 'byteLength': len(data)})
    binary.extend(data)
    accessors.append({'bufferView': len(views) - 1, 'componentType': component,
                      'count': count, 'type': kind, **extra})
    return len(accessors) - 1


def floats(rows, kind, bounds=False):
    flat = [value for row in rows for value in row]
    extra = {}
    if bounds:
        # Read back at the file's precision, so the bounds hold exactly.
        stored = [struct.unpack('<%df' % len(row), struct.pack('<%df' % len(row), *row))
                  for row in rows]
        extra = {'min': [min(column) for column in zip(*stored)],
                 'max': [max(column) for column in zip(*stored)]}
    return accessor(struct.pack(f'<{len(flat)}f', *flat), len(rows), 5126, kind, **extra)


primitives = []
for number, (points, normals, bones, faces) in enumerate(parts.values()):
    primitives.append({
        'attributes': {
            'POSITION': floats(points, 'VEC3', bounds=True),
            'NORMAL': floats(normals, 'VEC3'),
            'JOINTS_0': accessor(bytes(bone for row in bones for bone, _ in row),
                                 len(bones), 5121, 'VEC4'),
            'WEIGHTS_0': floats([[share for _, share in row] for row in bones], 'VEC4'),
        },
        'indices': accessor(struct.pack(f'<{len(faces)}H', *faces), len(faces), 5123, 'SCALAR'),
        'material': number,
    })


def turn(x=0.0, z=0.0):
    """Degrees about X, then about Z."""
    x, z = math.radians(x) / 2, math.radians(z) / 2
    return (math.sin(x) * math.cos(z), math.sin(x) * math.sin(z),
            math.cos(x) * math.sin(z), math.cos(x) * math.cos(z))


def clip(name, seconds, keys, pose):
    """Samples `pose(phase)`, phase going 0 to 1, into a clip.

    A pose names bones: (x, z) turns one, and 'lift' raises the hips. Every
    clip turns every bone, so moving between clips leaves none behind."""
    poses = [pose(key / keys) for key in range(keys + 1)]
    times = floats([(seconds * key / keys,) for key in range(keys + 1)], 'SCALAR', bounds=True)
    samplers, channels = [], []

    def channel(bone, path, values):
        samplers.append({'input': times, 'output': values})
        channels.append({'sampler': len(samplers) - 1,
                         'target': {'node': INDEX[bone] + 1, 'path': path}})

    for bone in INDEX:
        channel(bone, 'rotation', floats([turn(*p.get(bone, (0, 0))) for p in poses], 'VEC4'))
    x, y, z = REST['hips']
    channel('hips', 'translation', floats([(x, y + p.get('lift', 0), z) for p in poses], 'VEC3'))
    return {'name': name, 'samplers': samplers, 'channels': channels}


def idle(phase):
    breath = math.sin(math.tau * phase)
    return {'chest': (1 + breath, 0), 'head': (-1 - breath, 0), 'lift': 0.004 * breath,
            'arm_l': (2 * breath, 5), 'arm_r': (2 * breath, -5),
            'hand_l': (-10, 0), 'hand_r': (-10, 0)}


def stride(swing, bend, arms, elbow, lean, bounce):
    def pose(phase):
        sway = math.sin(math.tau * phase)

        def knee(offset):
            # Bent while the leg swings forward, nearly straight under weight.
            return bend * max(0.0, math.cos(math.tau * phase + offset)) + 4

        return {'leg_l': (-swing * sway, 0), 'leg_r': (swing * sway, 0),
                'shin_l': (knee(0), 0), 'shin_r': (knee(math.pi), 0),
                'arm_l': (arms * sway, 6), 'arm_r': (-arms * sway, -6),
                'hand_l': (-elbow, 0), 'hand_r': (-elbow, 0),
                'chest': (lean, 0), 'head': (-lean * 0.7, 0),
                'lift': bounce * math.cos(2 * math.tau * phase) - bounce}
    return pose


def jump(phase):
    reach = math.sin(min(phase * 2, 1) * math.pi / 2)
    return {'leg_l': (-55 * reach, 0), 'shin_l': (70 * reach, 0),
            'leg_r': (10 * reach, 0), 'shin_r': (40 * reach, 0),
            'arm_l': (-20 * reach, 75 * reach), 'arm_r': (-20 * reach, -75 * reach),
            'hand_l': (-20 * reach, 0), 'hand_r': (-20 * reach, 0),
            'chest': (8 * reach, 0)}


def wave(phase):
    up = min(1, phase * 5, (1 - phase) * 5)
    return {'arm_l': (0, 5), 'hand_l': (-10, 0),
            'arm_r': (0, -5 - 120 * up),
            'hand_r': (-10 * (1 - up), up * (-30 + 28 * math.sin(math.tau * 4 * phase))),
            'head': (0, 6 * up), 'chest': (0, 2 * up)}


animations = [
    clip('idle', 2.4, 12, idle),
    clip('walk', 0.8, 16, stride(27, 45, 24, 18, 3, 0.02)),
    clip('run', 0.52, 16, stride(44, 80, 45, 80, 12, 0.035)),
    clip('jump', 0.4, 8, jump),
    clip('wave', 2.0, 40, wave),
]

nodes = [{'name': 'hiker', 'mesh': 0, 'skin': 0}]
for name, parent, place in BONES:
    origin = REST[parent] if parent else (0, 0, 0)
    node = {'name': name, 'translation': [round(place[i] - origin[i], 4) for i in range(3)]}
    children = [INDEX[child] + 1 for child, above, _ in BONES if above == name]
    if children:
        node['children'] = children
    nodes.append(node)
inverse_bind = floats([(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1)
                       for _, _, (x, y, z) in BONES], 'MAT4')

document = {
    'asset': {'version': '2.0', 'generator': 'Sindri Model Animation Lab'},
    'scene': 0, 'scenes': [{'nodes': [0, 1]}], 'nodes': nodes,
    'meshes': [{'primitives': primitives}],
    'materials': [{'name': name, 'pbrMetallicRoughness': {
        'baseColorFactor': [*color, 1], 'metallicFactor': 0, 'roughnessFactor': 0.85}}
        for name, color in MATERIALS.items()],
    'skins': [{'joints': list(range(1, len(BONES) + 1)), 'inverseBindMatrices': inverse_bind}],
    'animations': animations,
    'bufferViews': views, 'accessors': accessors,
    'buffers': [{'byteLength': len(binary)}],
}
encoded = json.dumps(document, separators=(',', ':'), sort_keys=True).encode()
encoded += b' ' * (-len(encoded) % 4)
binary.extend(b'\0' * (-len(binary) % 4))
output = struct.pack('<III', 0x46546c67, 2, 12 + 8 + len(encoded) + 8 + len(binary))
output += struct.pack('<II', len(encoded), 0x4e4f534a) + encoded
output += struct.pack('<II', len(binary), 0x004e4942) + binary
Path(__file__).with_name('hiker.glb').write_bytes(output)
