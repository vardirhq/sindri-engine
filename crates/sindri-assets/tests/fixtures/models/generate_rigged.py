"""Regenerate the two-joint arm fixture using only Python's standard library.

A flat strip two units tall. The shoulder is at its foot and the elbow one unit
up; each vertex belongs to the elbow by its height. `bend` turns the elbow a
quarter turn and back over two seconds, `snap` jumps the shoulder sideways.
"""
import json
from pathlib import Path
import struct

binary = bytearray()
views = []
accessors = []


def accessor(data, count, component, kind, **extra):
    binary.extend(b'\0' * (-len(binary) % 4))
    views.append({'buffer': 0, 'byteOffset': len(binary), 'byteLength': len(data)})
    binary.extend(data)
    accessors.append({'bufferView': len(views) - 1, 'componentType': component,
                      'count': count, 'type': kind, **extra})
    return len(accessors) - 1


def floats(rows, kind, **extra):
    flat = [value for row in rows for value in row]
    return accessor(struct.pack(f'<{len(flat)}f', *flat), len(rows), 5126, kind, **extra)


rows = [0.0, 0.5, 1.0, 1.5, 2.0]
corners = [(x, y, 0.0) for y in rows for x in (-0.25, 0.25)]
triangles = []
for row in range(len(rows) - 1):
    at = row * 2
    triangles += [at, at + 1, at + 3, at, at + 3, at + 2]

positions = floats(corners, 'VEC3', min=[-0.25, 0, 0], max=[0.25, 2, 0])
normals = floats([(0, 0, 1)] * len(corners), 'VEC3')
joints = accessor(bytes([0, 1, 0, 0]) * len(corners), len(corners), 5121, 'VEC4')
weights = floats([(1 - y / 2, y / 2, 0, 0) for _, y, _ in corners], 'VEC4')
indices = accessor(struct.pack(f'<{len(triangles)}H', *triangles), len(triangles), 5123, 'SCALAR')


def moved(y):
    return (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, y, 0, 1)


inverse_bind = floats([moved(0), moved(-1)], 'MAT4')
quarter = 0.5 ** 0.5
bend_times = floats([(0,), (1,), (2,)], 'SCALAR', min=[0], max=[2])
bend_turns = floats([(0, 0, 0, 1), (0, 0, quarter, quarter), (0, 0, 0, 1)], 'VEC4')
snap_times = floats([(0,), (0.5,)], 'SCALAR', min=[0], max=[0.5])
snap_places = floats([(0, 0, 0), (3, 0, 0)], 'VEC3')

document = {
    'asset': {'version': '2.0', 'generator': 'Sindri deterministic rig fixture'},
    'scene': 0, 'scenes': [{'nodes': [0, 1]}],
    'nodes': [
        {'name': 'arm', 'mesh': 0, 'skin': 0},
        {'name': 'shoulder', 'children': [2]},
        {'name': 'elbow', 'translation': [0, 1, 0]},
    ],
    'meshes': [{'primitives': [{'attributes': {
        'POSITION': positions, 'NORMAL': normals, 'JOINTS_0': joints, 'WEIGHTS_0': weights,
    }, 'indices': indices, 'material': 0}]}],
    'materials': [{'name': 'sleeve', 'doubleSided': True, 'pbrMetallicRoughness': {
        'baseColorFactor': [1, 0.5, 0, 1], 'metallicFactor': 0, 'roughnessFactor': 1}}],
    'skins': [{'joints': [1, 2], 'inverseBindMatrices': inverse_bind}],
    'animations': [
        {'name': 'bend', 'samplers': [{'input': bend_times, 'output': bend_turns}],
         'channels': [{'sampler': 0, 'target': {'node': 2, 'path': 'rotation'}}]},
        {'name': 'snap', 'samplers': [
            {'input': snap_times, 'output': snap_places, 'interpolation': 'STEP'}],
         'channels': [{'sampler': 0, 'target': {'node': 1, 'path': 'translation'}}]},
    ],
    'bufferViews': views, 'accessors': accessors,
    'buffers': [{'byteLength': len(binary)}],
}
encoded = json.dumps(document, separators=(',', ':'), sort_keys=True).encode()
encoded += b' ' * (-len(encoded) % 4)
binary.extend(b'\0' * (-len(binary) % 4))
output = struct.pack('<III', 0x46546c67, 2, 12 + 8 + len(encoded) + 8 + len(binary))
output += struct.pack('<II', len(encoded), 0x4e4f534a) + encoded
output += struct.pack('<II', len(binary), 0x004e4942) + binary
Path(__file__).with_name('rigged-arm.glb').write_bytes(output)
