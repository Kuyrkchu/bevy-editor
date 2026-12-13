#!/usr/bin/env python3
"""Regenerate the optional Rill Scout with Forma 0.4.6, NumPy and SciPy.

Usage: python tools/make-scout.py --forma /path/to/forma --out Scout_animated.glb
The rigid armored parts receive one joint influence per vertex.
"""
import argparse
import json
import math
from pathlib import Path
import struct
import subprocess
import tempfile

import numpy as np
from scipy.spatial.transform import Rotation

def geometry():
    parts, lines = {}, []
    colors = {'armor':(.13,.45,.48),'dark':(.075,.115,.15),
              'light':(.66,.79,.78),'orange':(.99,.52,.16),
              'visor':(.045,.15,.21),'glow':(.22,.96,1.)}
    def add(name,bone,expr,mat):
        parts[name]=bone
        emiss=', emissive=(0.12,0.65,0.8), emissive_strength=1.5' if mat=='glow' else ''
        lines.append(f'{name} = {expr} | mat("{mat}", color={colors[mat]}, metallic=0.25, roughness=0.55{emiss})')
    def box(name,bone,xyz,dims,mat,bev=0):
        add(name,bone,f'box({dims[0]},{dims[1]},{dims[2]})'+(f' | bevel(all,{bev})' if bev else '')+f' | move{xyz}',mat)
    def ell(name,bone,xyz,dims,mat):
        add(name,bone,f'sphere(1) | scale{dims} | move{xyz}',mat)
    box('pelvis','hips',(0,0,.92),(.42,.27,.20),'dark',.035)
    box('belt','hips',(0,0,1.00),(.46,.29,.075),'orange',.018)
    box('core','spine',(0,0,1.17),(.35,.25,.28),'dark',.035)
    box('chest','spine',(0,0,1.33),(.62,.35,.34),'armor',.065)
    box('chestplate','spine',(0,-.183,1.35),(.46,.045,.22),'light',.016)
    box('reactor','spine',(0,-.216,1.35),(.15,.035,.075),'glow',.012)
    box('backpack','spine',(0,.22,1.32),(.39,.17,.29),'dark',.025)
    for side,s in [('L',1),('R',-1)]:
        box('pack_'+side,'spine',(s*.125,.305,1.32),(.10,.035,.21),'orange',.012)
    ell('neck','head',(0,0,1.54),(.09,.09,.10),'dark')
    box('helmet','head',(0,0,1.72),(.43,.36,.33),'armor',.065)
    box('face','head',(0,-.174,1.73),(.345,.08,.17),'visor',.035)
    for side,s in [('L',1),('R',-1)]:
        box('eye_'+side,'head',(s*.084,-.222,1.74),(.10,.022,.035),'glow',.007)
        box('ear_'+side,'head',(s*.223,0,1.72),(.055,.13,.14),'orange',.018)
    box('stripe','head',(0,-.005,1.89),(.085,.20,.035),'light',.009)
    box('antenna','head',(.14,.07,1.96),(.028,.028,.14),'dark',.004)
    ell('antenna_tip','head',(.14,.07,2.035),(.028,.028,.028),'orange')
    for side,s in [('L',1),('R',-1)]:
        u='upper_arm_'+side; f='forearm_'+side; hand='hand_'+side
        thigh='thigh_'+side; shin='shin_'+side; foot='foot_'+side
        ell('shoulder_joint_'+side,u,(s*.36,0,1.40),(.10,.10,.10),'dark')
        box('shoulder_'+side,u,(s*.40,0,1.39),(.23,.27,.23),'armor',.045)
        box('shoulder_mark_'+side,u,(s*.40,-.144,1.39),(.13,.028,.09),'orange',.01)
        box('upper_'+side,u,(s*.39,0,1.22),(.15,.16,.25),'dark',.025)
        ell('elbow_'+side,f,(s*.39,0,1.105),(.081,.081,.081),'dark')
        box('gauntlet_'+side,f,(s*.39,0,.96),(.19,.21,.25),'light',.035)
        box('wrist_'+side,f,(s*.39,0,.85),(.17,.18,.065),'armor',.01)
        box('fist_'+side,hand,(s*.39,-.012,.79),(.15,.16,.13),'dark',.024)
        ell('hip_joint_'+side,thigh,(s*.14,0,.91),(.106,.11,.105),'dark')
        box('thighplate_'+side,thigh,(s*.14,0,.72),(.21,.25,.34),'armor',.045)
        ell('knee_'+side,shin,(s*.14,0,.52),(.095,.095,.095),'dark')
        box('kneepad_'+side,shin,(s*.14,-.098,.52),(.16,.095,.15),'orange',.02)
        box('shinplate_'+side,shin,(s*.14,0,.32),(.19,.23,.32),'light',.035)
        box('boot_'+side,foot,(s*.14,-.07,.105),(.235,.37,.18),'armor',.034)
        box('sole_'+side,foot,(s*.14,-.07,.036),(.25,.39,.065),'dark',.01)
    return '\n'.join(lines)+'\n', parts

def rig(source, parts):
    b=source.read_bytes()
    n=struct.unpack_from('<I',b,12)[0]
    src=json.loads(b[20:20+n])
    raw=b[28+n:]
    def read(i):
        a=src['accessors'][i]; v=src['bufferViews'][a['bufferView']]
        dt={5126:'<f4',5123:'<u2',5125:'<u4'}[a['componentType']]
        k={'SCALAR':1,'VEC3':3,'VEC2':2,'VEC4':4}[a['type']]
        return np.frombuffer(raw,dtype=dt,count=a['count']*k,
            offset=v.get('byteOffset',0)+a.get('byteOffset',0)).reshape(-1,k).copy()
    j={'asset':{'version':'2.0','generator':'Forma 0.4.6 + Rill Python rig'},
       'scene':0,'scenes':[{'nodes':[0,1]}],
       'nodes':[{'name':'Scout_Mesh','mesh':0,'skin':0}],
       'meshes':[{'name':'Scout','primitives':[]}],
       'materials':src['materials'],'accessors':[],'bufferViews':[],
       'buffers':[{}],'skins':[],'animations':[]}
    if 'extensionsUsed' in src:
        j['extensionsUsed']=src['extensionsUsed']
    buf=bytearray()
    def acc(a,typ,component=5126,target=None,limits=False):
        a=np.asarray(a,dtype={5126:'<f4',5123:'<u2',5125:'<u4'}[component])
        buf.extend(b'\0'*((-len(buf))%4))
        v={'buffer':0,'byteOffset':len(buf),'byteLength':a.nbytes}
        buf.extend(a.tobytes())
        if target:
            v['target']=target
        vi=len(j['bufferViews']); j['bufferViews'].append(v)
        x={'bufferView':vi,'componentType':component,'count':len(a),'type':typ}
        if limits:
            x.update(min=np.min(a,axis=0).reshape(-1).tolist(),max=np.max(a,axis=0).reshape(-1).tolist())
        i=len(j['accessors']); j['accessors'].append(x); return i
    bones=[]; index={}
    def bone(name,parent,pos):
        i=len(bones); index[name]=i; pos=np.array(pos,float)
        pi=index[parent] if parent else None
        local=pos-(bones[pi][2] if pi is not None else 0)
        bones.append((name,pi,pos,local))
        j['nodes'].append({'name':name,'translation':local.tolist()})
        if pi is not None:
            j['nodes'][pi+1].setdefault('children',[]).append(i+1)
    bone('root',None,(0,0,0)); bone('hips','root',(0,.92,0))
    bone('spine','hips',(0,1.08,0)); bone('head','spine',(0,1.55,0))
    for s,sign in [('L',1),('R',-1)]:
        bone('upper_arm_'+s,'spine',(sign*.36,1.4,0))
        bone('forearm_'+s,'upper_arm_'+s,(sign*.39,1.105,0))
        bone('hand_'+s,'forearm_'+s,(sign*.39,.85,0))
        bone('thigh_'+s,'hips',(sign*.14,.91,0))
        bone('shin_'+s,'thigh_'+s,(sign*.14,.52,0))
        bone('foot_'+s,'shin_'+s,(sign*.14,.13,0))
    ib=[]
    for _,_,pos,_ in bones:
        m=np.eye(4); m[:3,3]=-pos; ib.append(m.T.flatten())
    j['skins']=[{'name':'Scout_Rig','inverseBindMatrices':acc(ib,'MAT4'),
                 'skeleton':1,'joints':list(range(1,len(bones)+1))}]
    for node in src['nodes']:
        bi=index[parts[node['name']]]
        scale=np.array(node.get('scale',[1,1,1]))
        trans=np.array(node.get('translation',[0,0,0]))
        if 'rotation' in node:
            raise ValueError('Unexpected rotated Forma part')
        for prim in src['meshes'][node['mesh']]['primitives']:
            a=prim['attributes']; v=read(a['POSITION'])*scale+trans
            norms=read(a['NORMAL'])/scale
            norms/=np.linalg.norm(norms,axis=1)[:,None]
            inds=read(prim['indices']).reshape(-1)
            joints=np.zeros((len(v),4),np.uint16); joints[:,0]=bi
            weights=np.zeros((len(v),4)); weights[:,0]=1
            j['meshes'][0]['primitives'].append({
                'attributes':{'POSITION':acc(v,'VEC3',target=34962,limits=True),
                    'NORMAL':acc(norms,'VEC3',target=34962),
                    'JOINTS_0':acc(joints,'VEC4',5123,34962),
                    'WEIGHTS_0':acc(weights,'VEC4',target=34962)},
                'indices':acc(inds,'SCALAR',5125,34963),
                'material':prim['material'],'mode':4})
    def pose(name,t):
        angles=np.zeros((len(bones),3)); offsets=np.zeros((len(bones),3))
        phase=2*math.pi*t
        def rot(n,x=0,y=0,z=0): angles[index[n]]=[x,y,z]
        def shift(n,y): offsets[index[n],1]=y
        if name=='Idle':
            shift('hips',.012*(1-math.cos(phase)))
            rot('spine',2*math.sin(phase)); rot('head',0,8*math.sin(phase))
            for side,s in [('L',1),('R',-1)]:
                rot('upper_arm_'+side,3*math.sin(phase),0,s*7); rot('forearm_'+side,-8)
        elif name in ('Walk','Run'):
            run=name=='Run'; amp=43 if run else 28
            shift('hips',(.055 if run else .025)*(-math.cos(2*phase)))
            rot('spine',-12 if run else -3,4*math.sin(phase))
            rot('head',4 if run else 0,-4*math.sin(phase))
            for side,s in [('L',1),('R',-1)]:
                w=s*math.sin(phase); k=max(0,-s*math.cos(phase))
                rot('thigh_'+side,-amp*w); rot('shin_'+side,(63 if run else 35)*k)
                rot('foot_'+side,-12*k); rot('upper_arm_'+side,amp*w,0,s*8)
                rot('forearm_'+side,-(65 if run else 16)-10*w)
        elif name=='Jump':
            lift=np.interp(t,[0,.15,.32,.5,.68,.85,1],[0,-.10,.24,.50,.24,-.10,0])
            bend=np.interp(t,[0,.15,.32,.5,.68,.85,1],[0,35,18,28,18,35,0])
            shift('hips',lift); rot('spine',-bend*.4)
            for side,s in [('L',1),('R',-1)]:
                rot('thigh_'+side,-bend); rot('shin_'+side,bend*1.6)
                rot('foot_'+side,-bend*.5); rot('upper_arm_'+side,-bend*1.6,0,s*12*math.sin(math.pi*t))
                rot('forearm_'+side,-bend*.7)
        elif name=='Wave':
            f=math.sin(math.pi*t)**.5
            rot('upper_arm_L',-15*f,0,145*f)
            rot('forearm_L',-20*f,0,25*f*math.sin(phase*3))
            rot('head',0,5*f,-5*f); rot('upper_arm_R',0,0,-6*f)
        return Rotation.from_euler('xyz',angles,degrees=True).as_quat(), offsets
    clips={'Idle':2.4,'Walk':1.0,'Run':.65,'Jump':1.1,'Wave':2.0}
    for name,duration in clips.items():
        ts=np.linspace(0,1,25); time=acc(ts*duration,'SCALAR',limits=True)
        qs,ofs=zip(*(pose(name,t) for t in ts)); qs=np.array(qs); ofs=np.array(ofs)
        anim={'name':name,'samplers':[],'channels':[]}
        for i,(_,_,_,local) in enumerate(bones):
            for path,values,typ in [('rotation',qs[:,i,:],'VEC4'),
                                    ('translation',ofs[:,i,:]+local,'VEC3')]:
                if path=='translation' and np.allclose(values,values[0]): continue
                if path=='rotation' and np.allclose(values,[0,0,0,1]): continue
                if path=='rotation':
                    for k in range(1,len(values)):
                        if np.dot(values[k-1],values[k])<0: values[k]*=-1
                sampler=len(anim['samplers'])
                anim['samplers'].append({'input':time,'output':acc(values,typ),'interpolation':'LINEAR'})
                anim['channels'].append({'sampler':sampler,'target':{'node':i+1,'path':path}})
        j['animations'].append(anim)
    j['buffers'][0]['byteLength']=len(buf)
    js=json.dumps(j,separators=(',',':')).encode(); js+=b' '*((-len(js))%4)
    buf.extend(b'\0'*((-len(buf))%4))
    return (struct.pack('<III',0x46546c67,2,12+8+len(js)+8+len(buf))+
            struct.pack('<II',len(js),0x4e4f534a)+js+
            struct.pack('<II',len(buf),0x004e4942)+buf)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--forma',default='forma',help='Trusted Forma 0.4.6 executable')
    parser.add_argument('--out',type=Path,required=True)
    args=parser.parse_args()
    if args.out.suffix.lower()!='.glb':
        parser.error('Output must end in .glb')
    if args.out.exists():
        parser.error('Refusing to overwrite an existing asset')
    code,parts=geometry()
    with tempfile.TemporaryDirectory(prefix='rill-scout-') as tmp:
        tmp=Path(tmp); source=tmp/'scout.forma'; mesh=tmp/'scout_static.glb'
        source.write_text(code,encoding='utf-8')
        program=Path(args.forma)
        exe=str(program.resolve()) if program.is_file() else args.forma
        subprocess.run([exe,'eval','--strict','--scene','--out',str(mesh),str(source)],
                       check=True,timeout=60)
        result=rig(mesh,parts)
    args.out.parent.mkdir(parents=True,exist_ok=True)
    with args.out.open('xb') as f:
        f.write(result)
    print(f'{args.out}: {len(result)} bytes, 16 joints, 5 clips')

if __name__=='__main__':
    main()
