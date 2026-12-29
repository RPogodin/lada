#!/usr/bin/env python3
"""Check that competing MCP suggestions cannot overwrite an accepted offer."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile


def encode(obj):
    return json.dumps(obj).encode() + b'\n'


def check(executable, root):
    args = [executable, '--workspace', root]

    def current():
        return json.loads((root / 'active.json').read_bytes())

    def ui(method, reject=False, **params):
        record = encode(dict(method=method, id=1, args=params))
        result = subprocess.run(args + ['ui-stdio'], input=record, stdout=subprocess.PIPE,
                                check=True, timeout=30)
        reply = json.loads(result.stdout)
        if reject:
            assert 'error' in reply
            return reply['error']
        assert 'error' not in reply, reply.get('error')
        return reply['value']

    initial = json.loads(subprocess.check_output(args + ['score']))
    version = initial['revision']
    original = initial['project']
    first = original['tracks'][0]['notes'][0]
    request = {'revision': version, 'track': 1, 'from': 0, 'to': 3840,
               'selected': [first['id']], 'request': 'Предложи сдвиг первой ноты'}
    invitation = ui('guardedAsk', expected='', request=request)
    processes = []
    try:
        # Keep each stdio session independent and give each the same invitation.
        for n in range(8):
            processes.append(subprocess.Popen(args + ['mcp', '--review-only'], stdin=subprocess.PIPE,
                                              stdout=subprocess.PIPE))
        for n, client in enumerate(processes):
            client.stdin.write(encode(dict(jsonrpc='2.0', id=1, method='initialize', params={
                'protocolVersion': '2025-11-25', 'capabilities': {},
                'clientInfo': {'name': f'Lada isolated QA {n}', 'version': '1'}})))
            client.stdin.flush()
        for client in processes:
            assert 'result' in json.loads(client.stdout.readline())
            client.stdin.write(encode(dict(jsonrpc='2.0', method='notifications/initialized')))
        for n, client in enumerate(processes):
            edit = dict(op='shift', track=1, ids=[first['id']], steps=n+1)
            take = dict(name=f'Вариант {n+1}', description='Сдвиг в шагах строя', edits=[edit])
            client.stdin.write(encode(dict(jsonrpc='2.0', id=2, method='tools/call', params={
                'name': 'propose', 'arguments': {'revision': version,
                'review_id': invitation['id'], 'takes': [take]}})))
            client.stdin.flush()
        responses = [json.loads(client.stdout.readline())['result'] for client in processes]
    finally:
        for client in processes:
            client.stdin.close()
            client.wait(timeout=20)
            client.stdout.close()
    winners = [n for n, r in enumerate(responses) if not r.get('isError')]
    assert len(winners) == 1, winners
    winner = winners[0] + 1
    assert current()['revision'] == version
    stale = ui('guardedAsk', reject=True, expected=invitation['id'], request=request)
    assert 'обновилось' in stale, stale
    kept = ui('review')['review']
    assert kept['status'] == 'proposed' and kept['takes'][0]['name'] == f'Вариант {winner}'
    ui('decide', revision=version, id=kept['id'], accepted=0, feedback='Оставить ритм')
    doc = current()
    assert doc['revision'] == version + 1
    moved = next(n for n in doc['project']['tracks'][0]['notes'] if n['id'] == first['id'])
    assert moved['step'] == first['step'] + winner
    ui('undo', revision=doc['revision'])
    assert current()['project'] == original
    print('8 MCP clients, 1 saved proposal, 7 rejected, stale UI protected, accept and full undo OK')


if __name__ == '__main__':
    program = sys.argv[1] if len(sys.argv) > 1 else 'dist/Lada.app/Contents/MacOS/edo'
    with tempfile.TemporaryDirectory(prefix='lada-review-') as name:
        check(Path(program).resolve(), Path(name) / 'Сессия автора')
