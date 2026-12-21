// Ask Direct3D for the same optimised shader bytecode that GPUI normally gets from fxc.
#define COBJMACROS
#include <windows.h>
#include <d3dcompiler.h>
#include <stdio.h>
int main(void) {
 const char *names[]={"quad","opaque_quad","shadow","path_tile","underline","monochrome_sprite","subpixel_sprite","polychrome_sprite"};
 for(int i=0;i<8;i++) for(int j=0;j<2;j++) {
  char name[96]; sprintf(name,"%s_%s",names[i],j?"fragment":"vertex");
  ID3DBlob *code=NULL,*errors=NULL;
  HRESULT hr=D3DCompileFromFile(L"shaders.hlsl",NULL,D3D_COMPILE_STANDARD_FILE_INCLUDE,name,j?"ps_4_1":"vs_4_1",D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&code,&errors);
  if(FAILED(hr)){if(errors)fprintf(stderr,"%s",(char*)ID3D10Blob_GetBufferPointer(errors));return 1;}
  printf("const %s_BYTES: &[u8] = &[",strupr(name));
  for(size_t k=0;k<ID3D10Blob_GetBufferSize(code);k++)printf("%d,",((unsigned char*)ID3D10Blob_GetBufferPointer(code))[k]);
  puts("];"); ID3D10Blob_Release(code);
 }
 return 0;
}