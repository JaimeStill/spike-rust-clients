import json
src='/home/jaime/.claude/projects/-home-jaime-experiments-spike-rust-clients/322bbfce-d3f4-4398-ab63-94d663848ee2.jsonl'
last=None
for l in open(src,errors='replace'):
    if 'cat > docs/decisions/0015-interface-crates.md' not in l: continue
    o=json.loads(l)
    for x in (o.get('message',{}).get('content') or []):
        if isinstance(x,dict) and x.get('type')=='tool_use' and 'cat > docs/decisions/0015' in x['input'].get('command',''): last=x['input']['command']
body=last.split("<<'EOF'\n",1)[1].split("\nEOF\n",1)[0]+"\n"
open('docs/decisions/0015-interface-crates.md','w').write(body); print(len(body.splitlines()))
