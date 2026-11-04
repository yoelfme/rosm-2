"""Load the native libraries of worker scripts once, before they start (#60).

The first load of each Mach-O file makes dyld register its code signature,
0.1 to 0.5 s per file on a new environment. This process imports, in the
selected environment, every module that the given worker scripts import at
module level, so the files are loaded the way a worker loads them. The list
comes from the scripts' sources: a repository module beside a worker (common,
payload, ...) is read for its own imports and never run. A ROS message class
loads its type support, and an imported rclpy loads its middleware, as a worker
does before Hello; no node or participant is created.

argv: worker scripts. stdout: one JSON line per script, then a summary.
Exit 1 names the first module that did not load."""
import ast
import importlib
import json
import sys
import time
from pathlib import Path


def optional(handlers):
    names = set()
    for handler in handlers:
        kind = handler.type
        for item in kind.elts if isinstance(kind, ast.Tuple) else [kind]:
            names.add(getattr(item, 'id', None))
    return bool(names & {'ImportError', 'ModuleNotFoundError', 'Exception', None})


def imports(path, local, seen, found, optional_found, guarded=False):
    """Module-level imports of `path`, recursing into repository modules."""
    if path in seen:
        return
    seen.add(path)
    def walk(body, guarded):
        for node in body:
            if isinstance(node, ast.Import):
                names = [alias.name for alias in node.names]
            elif isinstance(node, ast.ImportFrom) and node.level == 0:
                names = [node.module]
            elif isinstance(node, ast.Try):
                walk(node.body, guarded or optional(node.handlers))
                for part in (node.orelse, node.finalbody, *[h.body for h in node.handlers]):
                    walk(part, guarded)
                continue
            elif isinstance(node, (ast.If, ast.With)):
                walk(node.body, guarded)
                walk(getattr(node, 'orelse', []), guarded)
                continue
            else:
                continue
            for name in names:
                top = name.split('.')[0]
                if top in local:
                    imports(local[top], local, seen, found, optional_found, guarded)
                else:
                    (optional_found if guarded else found).setdefault(name, str(path))
    walk(ast.parse(path.read_text(), str(path)).body, guarded)


def type_supports(module):
    """Load the C type support of each ROS interface class the module holds."""
    count = 0
    for value in vars(module).values():
        load = getattr(type(value), '__import_type_support__', None)
        if isinstance(value, type) and load is not None:
            load()
            count += 1
    return count


def main():
    scripts = [Path(arg).resolve() for arg in sys.argv[1:]]
    # The repository modules a worker can reach: those beside any worker
    # folder, as the workers put their siblings on sys.path.
    local = {}
    for folder in {script.parent for script in scripts} | {s.parent.parent for s in scripts}:
        for candidate in folder.glob('*.py'):
            local.setdefault(candidate.stem, candidate)
        for candidate in folder.glob('*/*.py'):
            local.setdefault(candidate.stem, candidate)
    started = time.monotonic()
    total = 0
    for script in scripts:
        found, optional_found = {}, {}
        imports(script, local, set(), found, optional_found)
        began = time.monotonic()
        supports = 0
        for name in found:
            try:
                module = importlib.import_module(name)
            except Exception as error:
                print(json.dumps({'script': str(script), 'module': name, 'error': repr(error)}), flush=True)
                sys.exit(1)
            supports += type_supports(module)
        for name in optional_found:
            try:
                importlib.import_module(name)
            except Exception:
                pass
        if 'rclpy' in sys.modules:
            # Middleware library loads at init; the participant waits for a node.
            import rclpy
            from rclpy.context import Context
            context = Context()
            rclpy.init(args=[], context=context)
            rclpy.shutdown(context=context)
        total += len(found)
        print(json.dumps({'script': str(script), 'modules': len(found), 'type_supports': supports,
                          'seconds': round(time.monotonic() - began, 3)}), flush=True)
    print(json.dumps({'loaded': total, 'seconds': round(time.monotonic() - started, 3)}), flush=True)


main()
