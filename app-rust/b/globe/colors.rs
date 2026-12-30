use super::pow;
type Color=[f64;4];
fn mix(a:u32,b:u32,v:f64,stars:bool,k:f64,glow:bool)->Color{
    let rgb=|c:u32|[16,8,0].map(|shift:u32|{
        let x=((c>>shift)&255) as f64/255.;
        if x<=0.04045{x/12.92}else{unsafe{pow((x+0.055)/1.055,2.4)}}
    });
    let (a,b)=(rgb(a),rgb(b));
    let mut c=[0,1,2].map(|i|a[i]+(b[i]-a[i])*v);
    if stars{
        let [r,g,h]=c.map(|x|x*1.75*k);
        let q=[0.59719*r+0.35458*g+0.04823*h,0.076*r+0.90834*g+0.01566*h,0.0284*r+0.13383*g+0.83777*h]
            .map(|x|(x*(x+0.0245786)-0.000090537)/(x*(0.983729*x+0.432951)+0.238081));
        c=[1.60475*q[0]-0.53108*q[1]-0.07367*q[2],-0.10208*q[0]+1.10813*q[1]-0.00605*q[2],-0.00327*q[0]-0.07276*q[1]+1.07602*q[2]];
    }
    c=c.map(|x|{
        let x=x.clamp(0.,1.);
        if x<=0.0031308{x*12.92}else{1.055*unsafe{pow(x,1./2.4)}-0.055}
    });
    let top=if glow{c.into_iter().fold(0.004,f64::max)}else{1.};
    let [r,g,b]=c.map(|x|(255.*x/top+0.5) as u32 as f64);
    [r,g,b,top]
}

// 26 path styles per pass (two sets of 12 gradients plus one flow),
// then three point colors and three eleven-stop halos.
static mut COLORS:[Color;88]=[[0.;4];88];
#[no_mangle]
pub unsafe extern "C" fn palette(stars:bool,dark:bool)->*const f64{
    for (i,(a,b,shine)) in [(0xb8f7ff,0x4f9dff,if stars||dark{0xffffff}else{0x5ad9ef}),(0xffd09a,0xff7a1a,0xff9f43)].into_iter().enumerate(){
        for (offset,k,l,glow) in [(0,1.12,1.26,false),(26,0.037,0.06,true)]{
            let start=i*13+offset;
            for j in 0..12{COLORS[start+j]=mix(a,b,(j as f64+0.5)*3./36.,stars,k,glow)}
            COLORS[start+12]=mix(shine,shine,0.,stars,l,glow);
        }
    }
    for (i,(dot,halo)) in [(0xffffff,0xa9e9ff),(0x79d8ff,0x3fa8ff),(0xff9f43,0xff7a1a)].into_iter().enumerate(){
        COLORS[52+i]=mix(dot,0xffffff,if stars{0.22}else{0.},stars,1.45,false);
        for j in 0..=10{
            let u=j as f64/10.;
            let f=pow(1.-u*u,0.5);
            let k=2.4*pow(0.34*pow(f,2.4)+0.5*pow(f,9.),2.);
            COLORS[55+i*11+j]=mix(halo,halo,0.,true,k,true);
        }
    }
    (&raw const COLORS).cast()
}

#[test]
fn gradients(){
    unsafe{
        palette(false,false);
        assert_eq!(COLORS[12].to_owned(),[90.,217.,239.,1.]);
        assert_eq!(COLORS[54].to_owned(),[255.,159.,67.,1.]);
        palette(true,false);
        for c in COLORS{
            assert!(c[..3].iter().all(|v|(0.0..=255.).contains(v)));
            assert!((0.004..=1.).contains(&c[3]));
        }
    }
}
