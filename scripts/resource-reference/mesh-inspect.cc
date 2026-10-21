// Native loader observation; the independent source parser supplies expected geometry.
#include <fstream>
#include <iostream>
#include <json/json.h>
#include <gz/common/MeshManager.hh>
#include <gz/common/Mesh.hh>
#include <gz/common/SubMesh.hh>
#include <gz/common/Material.hh>
Json::Value vec(const gz::math::Vector3d &v){Json::Value a(Json::arrayValue);for(int i=0;i<3;++i)a.append(v[i]);return a;}
Json::Value color(const gz::math::Color &v){Json::Value a(Json::arrayValue);for(auto c:{v.R(),v.G(),v.B(),v.A()})a.append(c);return a;}
int main(int argc,char**argv){
 Json::Value result;bool valid=true;
 for(int i=1;i<argc;++i){auto mesh=gz::common::MeshManager::Instance()->Load(argv[i]);Json::Value o;o["path"]=argv[i];o["loaded"]=mesh!=nullptr;
  if(mesh){o["vertices"]=mesh->VertexCount();o["indices"]=mesh->IndexCount();o["normals"]=mesh->NormalCount();o["texcoords"]=mesh->TexCoordCount();o["bounds_min_m"]=vec(mesh->Min());o["bounds_max_m"]=vec(mesh->Max());double area=0;unsigned int triangles=0;
   for(unsigned int s=0;s<mesh->SubMeshCount();++s){auto sub=mesh->SubMeshByIndex(s).lock();Json::Value x;x["primitive_type"]=int(sub->SubMeshPrimitiveType());x["indices"]=sub->IndexCount();x["vertices"]=sub->VertexCount();x["normals"]=sub->NormalCount();x["texcoords"]=sub->TexCoordCount();
    for(unsigned int j=0;j+2<sub->IndexCount();j+=3){auto a=sub->Vertex(sub->Index(j));auto b=sub->Vertex(sub->Index(j+1));auto c=sub->Vertex(sub->Index(j+2));area+=(b-a).Cross(c-a).Length()/2;++triangles;}o["submeshes"].append(x);
   }o["triangles"]=triangles;o["area_m2"]=area;o["materials"]=Json::Value(Json::arrayValue);
   for(unsigned int m=0;m<mesh->MaterialCount();++m){auto material=mesh->MaterialByIndex(m);Json::Value x;x["texture_image"]=material->TextureImage();x["ambient"]=color(material->Ambient());x["diffuse"]=color(material->Diffuse());x["specular"]=color(material->Specular());x["emissive"]=color(material->Emissive());x["shininess"]=material->Shininess();x["transparency"]=material->Transparency();x["lighting"]=material->Lighting();x["depth_write"]=material->DepthWrite();x["blend"]=material->BlendStr();o["materials"].append(x);}
  }else valid=false;result["meshes"].append(o);
 }std::ifstream maps("/proc/self/maps");std::ofstream("mesh-loaded-maps.txt")<<maps.rdbuf();Json::StreamWriterBuilder w;w["precision"]=17;std::cout<<Json::writeString(w,result)<<'\n';return valid?0:1;
}
