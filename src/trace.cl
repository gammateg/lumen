inline float len3(float3 x){return sqrt(dot(x,x));}
inline float len2(float2 x){return sqrt(dot(x,x));}
#define SC __global const float4*
inline float corner(float3 q){
    float d=fmax(q.x,fmax(q.y,q.z));
    return d<=0.f?d:len3(fmax(q,0.f));
}
inline float2 field(SC scene,int count,float3 p){
    float d=1e10f; int id=0;
    for(int i=0;i<count;i++){
        SC a=scene+11+i*7;
        float4 pos=a[0];
        float3 q=p-pos.xyz;
        int op=(int)a[2].w;
        float limit=pos.w+(op==1?-d:d);
        if(op!=2 && (limit<=0.f||dot(q,q)>limit*limit))continue;
        int kind=(int)a[1].w;
        float3 r=(float3)(dot(q,a[1].xyz),dot(q,a[2].xyz),dot(q,a[3].xyz));
        float4 size=a[4];
        float t;
        if(kind==0)t=len3(q)-size.x;
        else if(kind==1)t=corner(fabs(r)-size.xyz)-size.w;
        else if(kind==2)t=corner((float3)(len2(r.xz)-size.x,fabs(r.y)-size.y,-1e10f))-size.w;
        else if(kind==3)t=len2((float2)(len2(r.xz)-size.x,r.y))-size.y;
        else t=len3((float3)(r.x,fmax(fabs(r.y)-size.y,0.f),r.z))-size.x;
        if(!op){
            if(t<d)id=i;
            float k=a[3].w;
            float h=fmax(k-fabs(d-t),0.f);
            d=fmin(d,t)-h*h/(4.f*fmax(k,1e-9f));
        }else{
            if(op==1)t=-t;
            if(t>d)id=i;
            float k=a[3].w;
            float h=fmax(k-fabs(d-t),0.f);
            d=fmax(d,t)+h*h/(4.f*fmax(k,1e-9f));
        }
    }
    return (float2)(d,id);
}
// Value noise in material coordinates. No external texture files.
inline float hash3(int3 p){
    uint h=(uint)p.x*1597334677u^(uint)p.y*3812015801u^(uint)p.z*2798796415u;
    h=(h^(h>>16))*2246822519u; h=(h^(h>>13))*3266489917u;
    return (float)(h^(h>>16))*2.3283064e-10f;
}
inline float grain(float3 p){
    int3 b=convert_int3(floor(p));
    float3 f=p-floor(p); f=f*f*(3.f-2.f*f);
    int3 x=(int3)(1,0,0),y=(int3)(0,1,0),z=(int3)(0,0,1);
    float4 v=mix((float4)(hash3(b),hash3(b+y),hash3(b+z),hash3(b+y+z)),
                 (float4)(hash3(b+x),hash3(b+x+y),hash3(b+x+z),hash3(b+x+y+z)),f.x);
    float2 u=mix(v.xz,v.yw,f.y);
    return mix(u.x,u.y,f.z);
}
inline float3 patina(SC s,int id,int mode,int plane,float3 p,float3 *normal){
    SC a=s+11+7*id;
    float3 q=p-a[0].xyz;
    float3 v=plane?p:(float3)(dot(q,a[1].xyz),dot(q,a[2].xyz),dot(q,a[3].xyz));
    float seed=hash3((int3)(id,3,7));
    float3 tex=v+seed*4.f;
    float3 c=1.f;float strength=.06f;
    if(mode==1||mode==2){
        float3 size=a[4].xyz;
        if(mode==1&&a[1].w==1.f){
            if(size.x>fmax(size.y,size.z))tex=tex.yxz;
            else if(size.z>size.y)tex=tex.xzy;
        }
        float3 wood=tex*(float3)(23.f,1.65f,23.f);
        if(mode==2)wood=p*(float3)(33.f,3.8f,33.f)+1.9f*grain(p*3.1f);
        float bend=grain(wood*.58f);
        wood.xz+=bend*.85f;
        float g=grain(wood);
        float fine=grain(wood*3.8f);
        float band=.5f+.5f*sin(wood.x*5.f+wood.z*7.f+8.f*g);
        if(mode==1){
            float streak=grain(wood*(float3)(9.f,2.1f,9.f));
            c=(.39f+.51f*g+.19f*band+.38f*fine)*(.69f+.61f*streak);
            strength=.13f;
            c*=mix((float3)(.86f,.76f,.69f),(float3)(1.1f,1.06f,1.f),seed);
        }else{
            float crack=smoothstep(.22f,.45f,g*.73f+fine*.27f);
            c=(.25f+.78f*crack)*(.61f+.6f*fine+.27f*band);
            c=mix(c,c*(float3)(.7f,1.38f,.62f),smoothstep(.55f,.81f,grain(p*3.f)));
            float furrow=grain(wood*2.7f+g);
            c*=.53f+.86f*furrow;
            strength=.66f;
        }
    }else if(mode==3||mode==5||mode==9){
        float dust=grain(tex*7.f)*.45f+grain(tex*25.f)*.35f+grain(tex*74.f)*.2f;
        c=(.57f+.85f*dust)*(.76f+.47f*seed);
        if(mode==3)c*=.65f+.62f*grain(tex*61.f);
        if(mode==9)c=mix(c,c*(float3)(2.1f,.88f,.45f),smoothstep(.60f,.76f,dust));
        strength=mode==5?.27f:.11f;
    }else if(mode==4||mode==10){
        float patch=grain(p*3.25f);
        float moss=grain(p*21.f+patch)*.6f+grain(p*54.f)*.4f;
        c=mix((float3)(.42f,.57f,.56f),(float3)(1.43f,1.12f,.65f),patch)*(.27f+1.52f*moss);
        c*=.59f+.68f*grain(p*124.f);strength=.71f;
        if(mode==10){c*=.4f+.88f*smoothstep(.4f,.69f,moss);strength=.8f;}
    }else if(mode==6){
        float vein=exp(-fabs(v.x)*650.f);
        c=(.75f+seed*.5f+vein*.36f)*(.77f+grain(tex*33.f)*.46f);
    }else if(mode==7){
        c=(.58f+.48f*grain(v*3.f+seed)+.19f*grain(v*19.f));
        strength=.012f;
    }
    float3 d=p*(mode==10?20.f:46.f);
    float3 bump=(float3)(grain(d),grain(d+5.73f),grain(d-2.65f))-.5f;
    *normal=normalize(*normal+bump*strength);
    return c;
}
// Ordered traversal of flattened BVH. Primitive intersections are local to the
// candidate AABB. Elliptic foliage is two sided and has no marching threshold.
inline float3 localvec(SC a,float3 q){return (float3)(dot(q,a[1].xyz),dot(q,a[2].xyz),dot(q,a[3].xyz));}
inline float3 worldvec(SC a,float3 q){return a[1].xyz*q.x+a[2].xyz*q.y+a[3].xyz*q.z;}
inline float2 slab(float3 lo,float3 hi,float3 o,float3 inv){
    float3 t0=(lo-o)*inv,t1=(hi-o)*inv;
    float3 a=fmin(t0,t1),b=fmax(t0,t1);
    return (float2)(fmax(a.x,fmax(a.y,a.z)),fmin(b.x,fmin(b.y,b.z)));
}
inline float3 inverseDir(float3 r){return copysign(1.f/fmax(fabs(r),1e-12f),r);}
inline float sdf(float3 p,int k,float4 b){
    if(k==0)return len3(p)-b.x;
    if(k==1)return corner(fabs(p)-b.xyz)-b.w;
    if(k==2)return corner((float3)(len2(p.xz)-b.x,fabs(p.y)-b.y,-1e8f))-b.w;
    if(k==3)return len2((float2)(len2(p.xz)-b.x,p.y))-b.y;
    p.y-=clamp(p.y,-b.y,b.y);return len3(p)-b.x;
}
inline float4 paint(SC s,int count,float3 p){
    float d=1e10f;float4 result=0.f;
    for(int i=0;i<count;i++){
        SC a=s+11+7*i;
        float t=sdf(localvec(a,p-a[0].xyz),(int)a[1].w,a[4]);
        int op=(int)a[2].w;
        if(op==1)t=-t;
        float k=a[3].w;
        float f=op?1.f:-1.f;
        float h=clamp(.5f+.5f*f*(t-d)/fmax(k,1e-9f),0.f,1.f);
        result=mix(result,a[5],h);
        d=mix(d,t,h)+f*k*h*(1.f-h);
    }
    return result;
}
inline float intersectObj(SC a,float3 origin,float3 dir,float nearT,float farT){
    float3 o=localvec(a,origin-a[0].xyz),r=localvec(a,dir);
    float4 b=a[4];
    int k=(int)a[1].w;
    if(k==5){
        float t=-o.z/r.z;
        if(t<nearT||t>farT||fabs(r.z)<1e-7f)return 1e8f;
        float2 uv=(o.xy+r.xy*t)/b.xy;
        float u=fabs(uv.y);
        return (u<1.f&&fabs(uv.x)<(1.f-uv.y*uv.y)*(.95f+.043f*sin(uv.y*36.f)))?t:1e8f;
    }
    if(k==0){
        float t=-dot(o,r);
        float3 v=o+r*t;
        float sq=b.x*b.x-dot(v,v);
        if(sq<0.f)return 1e8f;
        float w=sqrt(sq);
        return t-w>0.00015f?t-w:t+w;
    }
    if(k==1){
        float2 t=slab(-b.xyz-b.w,b.xyz+b.w,o,inverseDir(r));
        nearT=fmax(nearT,t.x);farT=fmin(farT,t.y+.0001f);
        if(nearT>farT)return 1e8f;
    }
    float t=nearT;
    for(int j=0;j<40&&t<=farT+.0001f;j++){
        float d=fabs(sdf(o+r*t,k,b));
        if(d<.000115f)return t;
        t+=d;
    }
    return 1e8f;
}
// Result is distance and shape index. -1 is sky, -2 is the floor.
inline float2 castRay(SC s,int count,float3 o,float3 r,float maxT,int shadow){
    float priority=-1.f,best=maxT;int hit=-1;
    if(s[10].z>0.f&&r.y<0.f&&o.y>0.f){
        float y=-o.y/r.y;if(y<best){best=y;hit=-2;}
    }
    SC tree=s+11+count*7;
    float3 inv=inverseDir(r);
    int end=(int)s[5].w;
    if(end==0){
        float t=.0005f;
        for(int j=0;j<175&&t<best;j++){
            float2 f=field(s,count,o+r*t);
            if(fabs(f.x)<.00025f)return (float2)(t,f.y);
            t+=fabs(f.x);
        }
        return (float2)(best,hit);
    }
    // Group traversal before doing expensive primitive work. Equal distances
    // use the original traversal rank so coincident materials remain stable.
    int i=0;
    while(i<end){
        float t0,t1,rank;
        int tag;
        for(;;){
            if(i>=end)return (float2)(best,hit);
            float4 low=tree[2*i],high=tree[2*i+1];
            tag=(int)low.w;
            rank=high.w;
            float2 range=slab(low.xyz,high.xyz,o,inv);
            t0=fmax(range.x,.00015f);
            t1=fmin(range.y,best);
            if(t0>t1){i=tag<0?-tag:i+1;continue;}
            i++;
            if(tag>0)break;
        }
        SC a=s+11+7*(tag-1);
        float t=intersectObj(a,o,r,t0,t1);
        if(t>.00014f&&(t<best||(t==best&&rank<priority))&&t<=t1+.0002f){
            priority=rank;
            best=t;
            hit=tag-1;
            if(shadow)break;
        }
    }
    return (float2)(best,hit);
}
inline float3 normalAt(SC a,float3 p,float3 r){
    float3 q=localvec(a,p-a[0].xyz);
    int k=(int)a[1].w;float4 b=a[4];
    float3 n;
    if(k==5)n=(float3)(.42f*q.x/b.x,.17f*q.y/b.y,1.f);
    else if(k==0)n=q;
    else if(k==4)n=(float3)(q.x,q.y-clamp(q.y,-b.y,b.y),q.z);
    else{
        float3 x=(float3)(.00024f,0,0),y=x.yxz,z=x.yzx;
        n=(float3)(sdf(q+x,k,b)-sdf(q-x,k,b),sdf(q+y,k,b)-sdf(q-y,k,b),sdf(q+z,k,b)-sdf(q-z,k,b));
    }
    n=dot(n,n)>1e-17f?normalize(worldvec(a,n)):-r;
    return dot(n,r)<0.f?n:-n;
}
inline float4 tileMap(SC a,float2 uv){
    int w=(int)a[0].x,h=(int)a[0].y;
    uv*=(float2)(a[0].z,-a[0].z);
    float2 q=(uv-floor(uv))*a[0].xy;
    int x=min((int)q.x,w-1),y=min((int)q.y,h-1);
    int x1=(x+1)%w,y1=(y+1)%h;
    float2 u=q-floor(q);
    return mix(mix(a[1+y*w+x],a[1+y*w+x1],u.x),mix(a[1+y1*w+x],a[1+y1*w+x1],u.x),u.y);
}
inline float4 texAt(SC s,int map,SC a,float3 p,float3 n,int floorFlag){
    float3 v=floorFlag?p:localvec(a,p-a[0].xyz);
    float3 axis=floorFlag?fabs(n):fabs(localvec(a,n));
    float2 uv=axis.x>fmax(axis.y,axis.z)?v.zy:(axis.y>axis.z?v.xz:v.xy);
    return tileMap(s+map,uv);
}
inline float3 tangentTo(float3 n){
    return normalize(cross(n,fabs(n.y)<.96f?(float3)(0,1,0):(float3)(1,0,0)));
}
inline float3 sampleDir(float3 n,float2 u,float width){
    float3 t=tangentTo(n);
    float theta=6.2831853f*u.x;
    return normalize(n*sqrt(fmax(0.f,1.f-width*width*u.y))+
        (t*cos(theta)+cross(n,t)*sin(theta))*(width*sqrt(u.y)));
}
inline float2 randPair(int2 xy,int sample,int total,int seed){
    float2 q=(float2)(hash3((int3)(xy,seed)),hash3((int3)(xy.yx,seed+7)));
    q+=(float2)(.61803398875f*sample,(float)sample/total);
    return q-floor(q);
}
inline float3 environment(SC s,float3 r){
    float3 c=mix(s[5].xyz,s[4].xyz,sqrt(fmax(r.y,0.f)));
    return c*(.61f+.74f*fmax(r.y,0.f));
}
inline float3 fresnel(float3 f0,float cosV){
    float z=1.f-clamp(cosV,0.f,1.f);
    return f0+(1.f-f0)*(z*z*z*z*z);
}
inline float3 ggx(float3 n,float3 v,float3 l,float rough,float3 f0){
    float3 h=normalize(v+l);
    float nv=fmax(dot(n,v),.001f),nl=fmax(dot(n,l),.001f),nh=fmax(dot(n,h),.001f);
    float a=fmax(rough*rough,.012f),aa=a*a;
    float d=nh*nh*(aa-1.f)+1.f;
    float gg=nl*sqrt(nv*nv*(1.f-aa)+aa)+nv*sqrt(nl*nl*(1.f-aa)+aa);
    return fresnel(f0,dot(h,v))*(aa*.5f/fmax(.000001f,d*d*gg));
}

inline float3 radiance(SC s,int count,float3 origin,float3 direction,int2 xy,int sample,int total,float4 *primary,float *surfaceId){
    int settings=(int)s[8].w;float4 cfg=s[settings];
    float3 o=origin,r=direction,throughput=1.f,outColor=0.f;
    float3 l=sampleDir(s[6].xyz,randPair(xy,sample,total,13),cfg.y);
    float3 sun=s[7].xyz;
    float distance=0.f;*primary=(float4)(0.f);*surfaceId=-1.f;
    int shiny=0;
    for(int pass=0;pass<3;pass++){
        float2 h=castRay(s,count,o,r,pass==0?175.f:48.f,0);
        int id=(int)h.y;
        if(id==-1){outColor+=throughput*environment(s,r);if(!pass)*primary=(float4)(outColor,0.f);break;}
        if(!pass){distance=h.x;*surfaceId=h.y;}
        int plane=(id==-2);
        id=max(id,0);
        SC a=s+11+7*id;
        float3 p=o+r*h.x;
        float3 normal=plane?(float3)(0,1,0):normalAt(a,p,r),n=normal;
        if(!plane&&s[5].w==0.f){
            float3 ex=(float3)(.00042f,0,0),ey=ex.yxz,ez=ex.yzx;
            float3 grad=(float3)(field(s,count,p+ex).x-field(s,count,p-ex).x,field(s,count,p+ey).x-field(s,count,p-ey).x,field(s,count,p+ez).x-field(s,count,p-ez).x);
            if(dot(grad,grad)>1e-18f)normal=n=normalize(grad);
        }
        int m=plane?9:16+7*id;
        float3 col=s[m].xyz;
        float metal=s[m].w,rough=s[m+1].x,glow=s[m+1].y;
        if(!plane&&s[5].w==0.f){float4 blended=paint(s,count,p);col=blended.xyz;metal=blended.w;}
        int mode=(int)(plane?s[10].w:s[m+1].z);
        int map=(int)(plane?s[settings+1].x:a[6].w);
        if(mode>0&&mode!=8&&(!pass||shiny))col*=patina(s,id,mode,plane,p,&n);
        if(map){
            float4 tex=texAt(s,map,a,p,normal,plane);
            col*=tex.xyz;
            if(tex.w>=0.f)rough=tex.w;
        }
        col=clamp(col,0.f,1.f);
        float3 start=p+normal*.0014f;
        float nl=dot(n,l),nv=clamp(-dot(r,n),0.f,1.f);
        float3 base=mix((float3)(.036f),col,metal);
        float3 F=fresnel(base,nv);
        float3 kd=col*(1.f-metal)*(1.f-F);
        int foliage=mode==6||mode==10;
        float3 direct=0.f;
        if(nl>0.f||foliage){
            float3 a0=dot(normal,l)>0.f?start:p-normal*.0014f;
            float2 block=castRay(s,count,a0,l,60.f,1);
            if(block.y==-1.f){
                direct=(kd+fmin(ggx(n,-r,l,rough,base),4.f))*fmax(nl,0.f)*sun;
                if(foliage)direct+=col*sun*(.57f*fmax(-nl,0.f));
            }
        }
        float3 localLight=0.f;
        for(int i=0;i<(int)s[7].w;i++){
            SC lamp=s+(int)s[6].w+2*i;
            float3 d=lamp[0].xyz-p;
            float d2=dot(d,d);
            if(d2>4.5f||d2<.014f)continue;
            float len=sqrt(d2);float3 ld=d/len;
            float cosL=dot(n,ld);if(cosL<0.f)continue;
            if(castRay(s,count,start,ld,len-.125f,1).y!=-1.f)continue;
            localLight+=lamp[1].xyz*(kd+fmin(ggx(n,-r,ld,rough,base),1.5f))*(cosL*.072f*lamp[0].w*(1.f-d2/4.5f)/(.102f+d2));
        }
        float3 ambient=mix((float3)(.094f,.073f,.052f),(float3)(.32f,.415f,.54f),n.y*.5f+.5f);
        float3 value=direct+localLight+col*glow+s[8].xyz*pow(1.f-nv,4.f)*.037f;
        if(mode==7){
            float3 uv=localvec(a,p-a[0].xyz);
            float stripe=uv.x+uv.z;
            float curtain=.64f+.21f*sin(68.f*stripe+3.f*grain(p*4.f))+.15f*grain(uv*8.f);
            value=col*glow*curtain+direct*.11f+localLight*.31f;
            F=fmin(F+.17f,1.f);
            kd*=.12f;
        }
        float3 refl=r-2.f*dot(n,r)*n;
        if(pass==2){
            value+=kd*ambient+F*environment(s,refl)*.6f;
            outColor+=throughput*fmin(value,1.45f);
            break;
        }
        if(pass&&!shiny)value=fmin(value,1.5f);
        float3 incoming=throughput;
        shiny=metal>.36f||rough<.34f||mode==7;
        if(shiny){
            value+=kd*ambient*.87f;
            r=sampleDir(refl,randPair(xy,sample,total,41+pass*13),rough*rough*.76f);
            throughput*=F*(1.f-.53f*rough);
        }else{
            value+=kd*ambient*.33f+F*environment(s,refl)*(.85f-.53f*rough);
            r=sampleDir(n,randPair(xy,sample,total,27+pass*91),1.f);
            throughput*=kd*.69f;
        }
        outColor+=incoming*value;
        if(!pass)*primary=(float4)(value,distance);
        if(dot(normal,r)<.001f)r=normalize(r-normal*dot(normal,r)+normal*.01f);
        o=start;
        if(glow>2.f)break;
    }
    float d=fmax(0.f,distance-length(origin-(float3)(s[2].w,s[3].w,s[4].w))+2.f);
    float haze=1.f-exp(-d*d*cfg.w);
    (*primary).xyz=mix((*primary).xyz,s[5].xyz*.61f,haze)*cfg.x;
    return mix(outColor,s[5].xyz*.61f,haze)*cfg.x;
}
__kernel void trace(SC s,__global float4* samples,int w,int h,int aa,int count,int offset,int rows){
    int u=get_global_id(0),v=get_global_id(1);
    if(u>=w*aa||v>=rows*aa)return;
    int x=u/aa,y=v/aa+offset;
    float dx=x-w*.5f+(u%aa+.5f)/aa,dy=y-h*.5f+(v%aa+.5f)/aa;
    float3 r=normalize(s[1].xyz+(s[2].xyz*dx-s[3].xyz*dy)*s[0].w);
    float3 o=s[0].xyz;
    int sample=u%aa+aa*(v%aa);
    float aperture=s[(int)s[8].w].z;
    if(aperture>0.f){
        float2 lens=randPair((int2)(x,y),sample,aa*aa,83);
        float theta=lens.x*6.2831853f;
        float3 delta=aperture*sqrt(lens.y)*(s[2].xyz*cos(theta)+s[3].xyz*sin(theta));
        float focus=length(o-(float3)(s[2].w,s[3].w,s[4].w));
        r=normalize(r*focus/dot(r,s[1].xyz)-delta);o+=delta;
    }
    float4 baseColor;float surfaceId;
    float3 color=radiance(s,count,o,r,(int2)(x,y),sample,aa*aa,&baseColor,&surfaceId);

    int idx=2*(v*w*aa+u);
    samples[idx]=baseColor;
    samples[idx+1]=(float4)(fmax(color-baseColor.xyz,0.f),surfaceId);
}

__kernel void resolve(SC samples,__global float4* pixels,__global float4* indirect,int w,int rows,int aa,int offset){
    int x=get_global_id(0),y=get_global_id(1);
    if(x>=w||y>=rows)return;
    int i=(y+offset)*w+x;
    float4 a=0.f,b=0.f;
    for(int u=0;u<aa;u++)for(int v=0;v<aa;v++){
        int k=((y*aa+v)*w*aa+x*aa+u)*2;
        a+=samples[k];b.xyz+=samples[k+1].xyz;
        if(u==aa/2&&v==aa/2)b.w=samples[k+1].w;
    }
    pixels[i]=a/(aa*aa);
    b.xyz/=aa*aa;
    indirect[i]=b;
}
// Single scattering. Sample positions along the view ray, testing visibility
// toward the sun at every step. Integrate once per output pixel.
__kernel void mist(SC s,SC pixels,__global float4* indirect,int count,int w,int h,int offset,int rows){
    int x=get_global_id(0),j=get_global_id(1);
    if(x>=w||j>=rows)return;
    int y=j+offset,i=y*w+x;
    float3 o=s[0].xyz;
    float3 r=normalize(s[1].xyz+(s[2].xyz*(x+.5f-w*.5f)-s[3].xyz*(y+.5f-h*.5f))*s[0].w);
    float focus=length(o-(float3)(s[2].w,s[3].w,s[4].w));
    float low=fmax(0.f,focus-4.f);
    float high=fmin(focus+14.f,pixels[i].w>0.f?pixels[i].w:200.f);
    float dist=high-low;
    if(dist<=0.f)return;
    float jitter=hash3((int3)(x,y,713)),amount=0.f;
    float strength=s[(int)s[8].w+1].z;
    float3 l=s[6].xyz;
    for(int k=0;k<16;k++){
        float t=low+dist*(k+jitter)/16.f;
        float3 p=o+t*r;
        float density=exp(-.099f*(t-low)-.097f*fmax(p.y,0.f));
        if(castRay(s,count,p,l,45.f,1).y==-1.f)amount+=density;
    }
    float mu=dot(r,l);
    float phase=.45f/pow(1.1225f-.7f*mu,1.5f);
    indirect[i].xyz+=s[7].xyz*(amount*dist*phase*strength/16.f);
}

// Filter indirect radiance separately. Depth and material boundaries protect
// fine railings, leaves and silhouettes. Only weak filtering on direct light.
__kernel void clean(SC direct,SC indirect,__global float4 *result,__global float4 *glow,int w,int h,int enabled){
    int x=get_global_id(0),y=get_global_id(1);if(x>=w||y>=h)return;
    int i=y*w+x;
    float4 center=direct[i],gi=indirect[i];
    float3 sum=0.f,lit=0.f;
    float wt=0.f,lt=0.f;
    int radius=enabled?3:0;
    for(int dy=-radius;dy<=radius;dy++)for(int dx=-radius;dx<=radius;dx++){
        int j=clamp(x+dx,0,w-1)+w*clamp(y+dy,0,h-1);
        float4 a=direct[j],b=indirect[j];
        if(b.w!=gi.w)continue;
        float z=(a.w-center.w)/(.01f+.004f*center.w);
        float rr=dx*dx+dy*dy;
        float f=1.f/(1.f+rr*.13f+z*z);
        sum+=b.xyz*f;wt+=f;
        float3 delta=(a.xyz-center.xyz)/(.045f+center.xyz*.39f);
        float l=f/(1.f+dot(delta,delta)+rr*.8f);
        lit+=l*a.xyz;lt+=l;
    }
    float3 c=mix(center.xyz,lit/fmax(lt,.0001f),.61f)+mix(gi.xyz,sum/fmax(wt,.0001f),.95f);
    result[i]=(float4)(c,1.f);
    glow[i]=fmax(result[i]-.95f,0.f);
}

__kernel void blur(SC src,__global float4* dst,int len,int step,int stride,int radius,int rows){
    // Process separate spans of each row in parallel with a halo on each side.
    int id=get_global_id(0),start=(id/rows)*64;
    if(start>=len)return;
    int base=(id%rows)*stride,end=min(start+64,len);
    float4 acc=0.f;
    for(int j=max(start-radius,0);j<min(start+radius,len);j++)acc+=src[base+j*step];
    for(int j=start;j<end;j++){
        if(j+radius<len)acc+=src[base+(j+radius)*step];
        dst[base+j*step]=acc/(2*radius+1);
        if(j>=radius)acc-=src[base+(j-radius)*step];
    }
} 
__kernel void finish_rgb(SC pixels,SC glow,__global uchar *rgb,int w,int h){
    if(get_global_id(0)>=w||get_global_id(1)>=h)return;
    int i=get_global_id(1)*w+get_global_id(0);
    float x=(float)get_global_id(0)/w-.5f,y=(float)get_global_id(1)/h-.5f;
    float3 c=fmax((pixels[i].xyz+glow[i].xyz*.36f)*(1.f-.74f*(x*x+y*y)),0.f);
    float3 mapped=c*(2.51f*c+.03f)/(c*(2.43f*c+.59f)+.14f);
    vstore3(convert_uchar3_sat_rtz(255.f*pow(mapped,(float3)(1.f/2.2f))),i,rgb);
}
