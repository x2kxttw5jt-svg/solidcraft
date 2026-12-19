import json, socket, sys, time, os
PORT=int(os.environ.get("PORT","47811")); TOKEN=os.environ["TOK"]
s=socket.create_connection(("127.0.0.1",PORT)); f=s.makefile("rw")
n=[0]; first=[True]
def call(method, params=None):
    n[0]+=1; req={"id":n[0],"method":method,"params":params or {}}
    if first[0]: req["token"]=TOKEN; first[0]=False
    f.write(json.dumps(req)+"\n"); f.flush()
    while True:
        line=f.readline()
        if not line: raise SystemExit("closed")
        r=json.loads(line)
        if r.get("id")==n[0]: return r
def ex(cmd, p): 
    r=call("engine.execute",{"command":cmd,"params":p}); print(cmd, json.dumps(r)[:300]); return r
if __name__=="__main__":
    for line in sys.stdin:
        line=line.strip()
        if not line: continue
        m,_,p=line.partition(" ")
        r=call(m, json.loads(p) if p else {})
        print(m, json.dumps(r)[:int(os.environ.get("LIM","1500"))]); sys.stdout.flush()
