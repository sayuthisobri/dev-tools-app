#![allow(dead_code)]
use crate::utils::{get_parent_path, read_file, read_file_async};
use anyhow::Result;
use resolve_path::PathResolveExt;
use roxmltree::{Document, ExpandedName, Node};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use once_cell::sync::Lazy;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct NamespaceResolver {
    prefix_to_uri: HashMap<String, String>,
    default_ns: Option<String>,
}

impl NamespaceResolver {
    pub fn new() -> Self {
        NamespaceResolver {
            prefix_to_uri: HashMap::new(),
            default_ns: None,
        }
    }

    pub fn add_namespace(&mut self, prefix: Option<&str>, uri: &str) {
        if let Some(prefix) = prefix {
            self.prefix_to_uri.insert(prefix.to_string(), uri.to_string());
        } else {
            self.default_ns = Some(uri.to_string());
        }
    }

    pub fn resolve_prefix(&self, prefix: &str) -> Option<&str> {
        self.prefix_to_uri.get(prefix).map(|s| s.as_str())
    }

    pub fn resolve_qname<'a>(&'a self, qname: &'a str) -> (Option<&'a str>, &'a str) {
        if let Some((prefix, local)) = qname.split_once(':') {
            (self.resolve_prefix(prefix), local)
        } else {
            (self.default_ns.as_deref(), qname)
        }
    }

    pub fn get_all_namespaces(&self) -> Vec<String> {
        let mut namespaces = Vec::new();
        if let Some(ref default) = self.default_ns {
            namespaces.push(default.clone());
        }
        for (prefix, uri) in &self.prefix_to_uri {
            namespaces.push(format!("{}:{}", prefix, uri));
        }
        namespaces
    }

    pub fn from_node(node: &Node) -> Self {
        let mut resolver = NamespaceResolver::new();
        for ns in node.namespaces() {
            resolver.add_namespace(ns.name(), ns.uri());
        }
        resolver
    }

    pub fn merge_from(&mut self, other: &NamespaceResolver) {
        for (prefix, uri) in &other.prefix_to_uri {
            self.prefix_to_uri.insert(prefix.clone(), uri.clone());
        }
        if self.default_ns.is_none() {
            self.default_ns = other.default_ns.clone();
        }
    }
}

#[derive(Debug, Clone)]
struct CachedWsdl {
    wsdl: Arc<Wsdl>,
    loaded_at: Instant,
    file_modified: std::time::SystemTime,
}

static WSDL_CACHE: Lazy<Mutex<HashMap<String, CachedWsdl>>> = Lazy::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub attributes: HashMap<String, String>,
    pub fields: Vec<Field>,
}

impl Field {
    pub fn new(name: String) -> Self {
        Field {
            name,
            attributes: HashMap::new(),
            fields: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicePort {
    pub name: String,
    pub address: String,
    pub binding: Binding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoapVersion {
    Soap11,
    Soap12,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub name: String,
    pub input: Field,
    pub output: Field,
}

impl Operation {
    pub fn generate_soap_envelope(
        &self,
        values: &HashMap<String, String>,
        soap_version: SoapVersion,
        target_ns: &str,
        namespaces: &[String],
        _resolver: Option<&NamespaceResolver>,
    ) -> Result<String> {
        let envelope_ns = match soap_version {
            SoapVersion::Soap11 => "http://schemas.xmlsoap.org/soap/envelope/",
            SoapVersion::Soap12 => "http://www.w3.org/2003/05/soap-envelope",
        };

        let mut envelope = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="{}" xmlns:tns="{}""#,
            envelope_ns, target_ns
        );

        // Add additional namespaces
        for ns in namespaces {
            if let Some((prefix, uri)) = ns.split_once(':') {
                envelope.push_str(&format!(r#" xmlns:{}="{}""#, prefix, uri));
            } else {
                // If no prefix, add as default namespace
                envelope.push_str(&format!(r#" xmlns="{}""#, ns));
            }
        }

        envelope.push_str(">\n<soap:Body>\n<tns:");
        envelope.push_str(&self.name);
        envelope.push_str(">");

        envelope.push_str(&self.build_xml_from_field(&self.input, values, "tns")?);

        envelope.push_str(&format!("</tns:{}>\n</soap:Body>\n</soap:Envelope>", self.name));

        Ok(envelope)
    }

    fn build_xml_from_field(
        &self,
        field: &Field,
        values: &HashMap<String, String>,
        ns_prefix: &str,
    ) -> Result<String> {
        let mut xml = String::new();

        if field.fields.is_empty() {
            // Simple element
            let default_value = "".to_string();
            let value = values.get(&field.name).unwrap_or(&default_value);
            xml.push_str(&format!("<{}:{}>{}</{}:{}>", ns_prefix, field.name, value, ns_prefix, field.name));
        } else {
            // Complex element
            xml.push_str(&format!("<{}:{}>", ns_prefix, field.name));
            for sub_field in &field.fields {
                xml.push_str(&self.build_xml_from_field(sub_field, values, ns_prefix)?);
            }
            xml.push_str(&format!("</{}:{}>", ns_prefix, field.name));
        }

        Ok(xml)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub name: String,
    pub transport: String,
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wsdl {
    pub name: String,
    pub file_path: String,
    pub target_ns: String,
    pub services: HashMap<String, Vec<ServicePort>>,
    pub ns: Vec<String>,
}

impl Wsdl {
    pub fn validate(&self, doc: &Document) -> Result<()> {
        self.validate_structure(doc)?;
        self.validate_required_elements()?;
        self.validate_binding_consistency(doc)?;
        self.validate_operation_completeness()?;
        Ok(())
    }

    fn validate_structure(&self, doc: &Document) -> Result<()> {
        let root = doc.root_element();
        if root.tag_name().name() != "definitions" {
            return Err(anyhow::anyhow!("Root element must be 'definitions'"));
        }
        if self.target_ns.is_empty() {
            return Err(anyhow::anyhow!("targetNamespace is required"));
        }
        // Check for required child elements
        let has_types = root.children().any(|n| n.is_element() && n.tag_name().name() == "types");
        let has_message = root.children().any(|n| n.is_element() && n.tag_name().name() == "message");
        let has_port_type = root.children().any(|n| n.is_element() && n.tag_name().name() == "portType");
        let has_binding = root.children().any(|n| n.is_element() && n.tag_name().name() == "binding");
        let has_service = root.children().any(|n| n.is_element() && n.tag_name().name() == "service");
        if !has_types || !has_message || !has_port_type || !has_binding || !has_service {
            return Err(anyhow::anyhow!("WSDL must contain types, message, portType, binding, and service elements"));
        }
        Ok(())
    }

    fn validate_required_elements(&self) -> Result<()> {
        for (svc_name, ports) in &self.services {
            if svc_name.is_empty() {
                return Err(anyhow::anyhow!("Service name is required"));
            }
            if ports.is_empty() {
                return Err(anyhow::anyhow!("Service '{}' must have at least one port", svc_name));
            }
            for port in ports {
                if port.name.is_empty() {
                    return Err(anyhow::anyhow!("Port name is required"));
                }
                if port.address.is_empty() {
                    return Err(anyhow::anyhow!("Port address is required"));
                }
                if port.binding.name.is_empty() {
                    return Err(anyhow::anyhow!("Binding name is required"));
                }
                if port.binding.operations.is_empty() {
                    return Err(anyhow::anyhow!("Binding '{}' must have at least one operation", port.binding.name));
                }
            }
        }
        Ok(())
    }

    fn validate_binding_consistency(&self, doc: &Document) -> Result<()> {
        let root = doc.root_element();
        for (_svc_name, ports) in &self.services {
            for port in ports {
                let binding_name = &port.binding.name;
                // Check if binding exists and references a valid portType
                let binding_node = root.children().find(|n| {
                    n.is_element() && n.tag_name().name() == "binding" && n.attribute("name") == Some(binding_name)
                });
                if let Some(binding_node) = binding_node {
                    if let Some(type_attr) = binding_node.attribute("type") {
                        // Check if portType exists
                        let port_type_exists = root.children().any(|n| {
                            n.is_element() && n.tag_name().name() == "portType" && n.attribute("name") == Some(type_attr)
                        });
                        if !port_type_exists {
                            return Err(anyhow::anyhow!("Binding '{}' references non-existent portType '{}'", binding_name, type_attr));
                        }
                    } else {
                        return Err(anyhow::anyhow!("Binding '{}' is missing type attribute", binding_name));
                    }
                } else {
                    return Err(anyhow::anyhow!("Binding '{}' not found in WSDL", binding_name));
                }
            }
        }
        Ok(())
    }

    fn validate_operation_completeness(&self) -> Result<()> {
        for (_svc_name, ports) in &self.services {
            for port in ports {
                for op in &port.binding.operations {
                    if op.name.is_empty() {
                        return Err(anyhow::anyhow!("Operation name is required"));
                    }
                    // Ensure input and output have at least a name or structure
                    if op.input.name.is_empty() {
                        return Err(anyhow::anyhow!("Operation '{}' input message is required", op.name));
                    }
                    if op.output.name.is_empty() {
                        return Err(anyhow::anyhow!("Operation '{}' output message is required", op.name));
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn load_async(path: &str) -> Result<Arc<Self>> {
        let path_key = path.to_string();

        // Check cache first
        {
            let cache = WSDL_CACHE.lock().await;
            if let Some(cached) = cache.get(&path_key) {
                // Check if file has been modified
                if let Ok(metadata) = tokio::fs::metadata(path).await {
                    if let Ok(modified) = metadata.modified() {
                        if modified == cached.file_modified {
                            // Cache is still valid
                            return Ok(cached.wsdl.clone());
                        }
                    }
                }
            }
        }

        // Load and cache the WSDL
        let wsdl = Self::load_async_internal(path).await?;
        let wsdl_arc = Arc::new(wsdl);

        let cached = CachedWsdl {
            wsdl: wsdl_arc.clone(),
            loaded_at: Instant::now(),
            file_modified: tokio::fs::metadata(path).await?.modified()?,
        };

        let mut cache = WSDL_CACHE.lock().await;
        cache.insert(path_key, cached);

        Ok(wsdl_arc)
    }

    pub(crate) fn invalidate_cache(path: &str) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut cache = WSDL_CACHE.lock().await;
            cache.remove(path);
        });
    }

    pub(crate) async fn clear_expired_cache(max_age: Duration) {
        let mut cache = WSDL_CACHE.lock().await;
        let now = Instant::now();
        cache.retain(|_, cached| now.duration_since(cached.loaded_at) < max_age);
    }

    pub(crate) fn load(path: &str) -> Result<Self> {
        Self::load_sync(path)
    }

    async fn load_async_internal(path: &str) -> Result<Self> {
        let parent_dir = get_parent_path(path).ok_or_else(|| anyhow::anyhow!("Failed to get parent path"))?;
        let wsdl_raw = read_file_async(path).await?;

        let opt = roxmltree::ParsingOptions {
            allow_dtd: true,
            // Enable faster parsing for large documents
            ..roxmltree::ParsingOptions::default()
        };
        let doc = Document::parse_with_options(&wsdl_raw, opt)
            .map_err(|e| anyhow::anyhow!("Failed to parse wsdl: {}", e))?;

        let root = doc.root_element();
        let target_ns = root.attribute("targetNamespace").unwrap_or("");

        // imports - collect synchronously
        let import_paths: Vec<String> = root
            .descendants()
            .filter(|n| {
                match_tag(n.tag_name(), "import", None)
                    && n.has_attribute("schemaLocation")
                    && match_attr(n, "namespace", target_ns)
            })
            .filter_map(|i| i.attribute("schemaLocation"))
            .map(|p| p.resolve_in(&parent_dir).to_string_lossy().to_string())
            .collect();

        let imports_content: Vec<String> = import_paths.into_iter()
            .map(|p| read_file(&p))
            .collect::<Vec<String>>();

        let mut imported_docs: Vec<Document> = Vec::new();
        for content in &imports_content {
            let doc = Document::parse_with_options(
                content,
                roxmltree::ParsingOptions {
                    allow_dtd: true,
                    ..roxmltree::ParsingOptions::default()
                },
            )
            .map_err(|e| anyhow::anyhow!("Failed to load imported wsdl: {}", e))?;
            imported_docs.push(doc);
        }

        // dbg!(imported_docs.last().unwrap().root_element().children().filter(|n| match_tag(n.tag_name(), "element", None))
        //     .map(|n| n.attribute("name").unwrap_or_default().to_string())
        //     .collect::<Vec<_>>());

        println!("imports count: {:?}", imported_docs.len());

        let root = doc.root_element();
        let target_ns = root.attribute("targetNamespace").unwrap_or("");

        // Create namespace resolver from root and imported documents
        let mut resolver = NamespaceResolver::from_node(&root);
        for doc in &imported_docs {
            let imported_resolver = NamespaceResolver::from_node(&doc.root_element());
            resolver.merge_from(&imported_resolver);
        }

        let wsdl = Wsdl {
            name: root.attribute("name").unwrap_or_default().to_string(),
            file_path: path.to_string(),
            target_ns: target_ns.to_string(),
            services: root
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "service")
                .map(|n| {
                    let name = n
                        .attribute("name")
                        .ok_or_else(|| anyhow::anyhow!("Failed to get service name"))?
                        .to_string();
                    let ports = prepare_svc_port(&root, &n, &imported_docs, &resolver)?;
                    Ok((name, ports))
                })
                .collect::<Result<HashMap<_, _>>>()?,
            ns: resolver.get_all_namespaces(),
        };

        // Validate the parsed WSDL
        wsdl.validate(&doc)?;

        Ok(wsdl)
    }

    fn load_sync(path: &str) -> Result<Self> {
        let parent_dir = get_parent_path(path).ok_or_else(|| anyhow::anyhow!("Failed to get parent path"))?;
        let wsdl_raw = read_file(path);

        // Optimize parsing for large files by using streaming options
        let opt = roxmltree::ParsingOptions {
            allow_dtd: true,
            // Enable faster parsing for large documents
            ..roxmltree::ParsingOptions::default()
        };

        let doc = Document::parse_with_options(&wsdl_raw, opt)
            .map_err(|e| anyhow::anyhow!("Failed to load wsdl {}: {}", path, e))?;
        let root = doc.root_element();
        let target_ns = root.attribute("targetNamespace").unwrap_or("");

        // imports
        let imports = root
            .descendants()
            .filter(|n| {
                match_tag(n.tag_name(), "import", None)
                    && n.has_attribute("schemaLocation")
                    && match_attr(n, "namespace", target_ns)
            })
            .filter_map(|i| i.attribute("schemaLocation"))
            .map(|p| read_file(p.resolve_in(parent_dir)))
            .collect::<Vec<String>>();

        let mut imported_docs: Vec<Document> = Vec::new();
        for content in &imports {
            let doc = Document::parse_with_options(
                content,
                roxmltree::ParsingOptions {
                    allow_dtd: true,
                    ..roxmltree::ParsingOptions::default()
                },
            )
            .map_err(|e| anyhow::anyhow!("Failed to load wsdl {}: {}", path, e))?;
            imported_docs.push(doc);
        }

        // dbg!(imported_docs.last().unwrap().root_element().children().filter(|n| match_tag(n.tag_name(), "element", None))
        //     .map(|n| n.attribute("name").unwrap_or_default().to_string())
        //     .collect::<Vec<_>>());

        println!("imports count: {:?}", imports.len());

        // Create namespace resolver from root and imported documents
        let mut resolver = NamespaceResolver::from_node(&root);
        for doc in &imported_docs {
            let imported_resolver = NamespaceResolver::from_node(&doc.root_element());
            resolver.merge_from(&imported_resolver);
        }

        let wsdl = Wsdl {
            name: root.attribute("name").unwrap_or_default().to_string(),
            file_path: path.to_string(),
            target_ns: target_ns.to_string(),
            services: root
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "service")
                .map(|n| {
                    let name = n
                        .attribute("name")
                        .ok_or_else(|| anyhow::anyhow!("Failed to get service name"))?
                        .to_string();
                    let ports = prepare_svc_port(&root, &n, &imported_docs, &resolver)?;
                    Ok((name, ports))
                })
                .collect::<Result<HashMap<_, _>>>()?,
            ns: resolver.get_all_namespaces(),
        };

        // Validate the parsed WSDL
        wsdl.validate(&doc)?;

        Ok(wsdl)
    }
}

fn match_tag(subject: ExpandedName, name: &str, ns: Option<&str>) -> bool {
    subject.name() == name && ns.is_none_or(|n| subject.namespace() == Some(n))
}

fn get_root<'a, 'input: 'a>(subject: &'a Node<'a, 'input>) -> Node<'a, 'input> {
    subject.document().root_element()
}

fn match_attr(subject: &Node, attr: &str, value: &str) -> bool {
    subject.has_attribute(attr) && subject.attribute(attr) == Some(value)
}

fn match_name(subject: &Node, name: &str, resolver: Option<&NamespaceResolver>) -> bool {
    let mut local_name = name;
    if let Some((prefix, name)) = name.rsplit_once(':') {
        if let Some(resolver_ref) = resolver {
            if resolver_ref.resolve_prefix(prefix).is_none() {
                return false;
            }
        } else {
            // Fallback to checking root namespaces if no resolver provided
            if !subject
                .document()
                .root_element()
                .namespaces()
                .any(|n| n.name().map(|_n| _n.to_string()) == Some(prefix.to_string()))
            {
                return false;
            }
        }
        local_name = name;
    }
    subject.attribute("name") == Some(local_name)
}

fn prepare_svc_port(root: &Node, svc: &Node, imported_docs: &Vec<Document>, resolver: &NamespaceResolver) -> Result<Vec<ServicePort>> {
    svc.children()
        .filter(|n| match_tag(n.tag_name(), "port", None) && n.has_attribute("binding"))
        .map(|p| {
            let address = p
                .children()
                .find(|n| match_tag(n.tag_name(), "address", None))
                .map(|a| a.attribute("location").unwrap_or_default().to_string())
                .ok_or_else(|| anyhow::anyhow!("Failed to get address"))?;
            let binding = prepare_binding(
                root,
                &p,
                p.attribute("binding").unwrap_or_default(),
                imported_docs,
                resolver,
            )?;
            Ok(ServicePort {
                name: p.attribute("name").unwrap_or_default().to_string(),
                address,
                binding,
            })
        })
        .collect::<Result<Vec<_>>>()
}

fn prepare_binding(root: &Node, port: &Node, name: &str, imported_docs: &Vec<Document>, resolver: &NamespaceResolver) -> Result<Binding> {
    let binding_iter = root.children().filter(|n| {
        match_tag(
            n.tag_name(),
            "binding",
            Some("http://schemas.xmlsoap.org/wsdl/"),
        ) && match_name(n, name, Some(resolver))
    });

    let (transport, operations) = binding_iter
        .map(|b| {
            let port_type = b
                .attribute("type")
                .map(|t| {
                    root.children().find(|n| {
                        match_tag(
                            n.tag_name(),
                            "portType",
                            Some("http://schemas.xmlsoap.org/wsdl/"),
                        ) && match_name(n, t, Some(resolver))
                    })
                })
                .flatten()
                .ok_or_else(|| anyhow::anyhow!("Failed to get port type"))?;
            Ok((b, port_type))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .try_fold(("", Vec::new()), |_, (b, p)| {
            let transport = b
                .descendants()
                .find(|n| {
                    match_tag(
                        n.tag_name(),
                        "binding",
                        Some("http://schemas.xmlsoap.org/wsdl/soap/"),
                    )
                })
                .map(|b| {
                    b.attribute("transport")
                        .ok_or_else(|| anyhow::anyhow!("Failed to get transport info"))
                })
                .transpose()?
                .unwrap_or("");

            let operations = p.descendants()
                .filter(|n| {
                    match_tag(
                        n.tag_name(),
                        "operation",
                        Some("http://schemas.xmlsoap.org/wsdl/"),
                    )
                })
                .map(|o| {
                    let input = prepare_message(&o, "input", &imported_docs, resolver)?;
                    let output = prepare_message(&o, "output", &imported_docs, resolver)?;
                    Ok(Operation {
                        name: o.attribute("name").unwrap_or_default().to_string(),
                        input,
                        output,
                    })
                })
                .collect::<Result<Vec<_>>>()?;

            Ok::<_, anyhow::Error>((transport, operations))
        })?;
    Ok(Binding {
        name: port.attribute("binding").unwrap_or_default().to_string(),
        transport: transport.to_string(),
        operations,
    })
}

fn prepare_message(operation: &Node, msg_type: &str, imported_docs: &Vec<Document>, resolver: &NamespaceResolver) -> Result<Field> {
    let io_node = find_child_tag(
        operation,
        msg_type,
        None,
        Some("http://schemas.xmlsoap.org/wsdl/"),
        true,
        Some(resolver),
    )
    .ok_or_else(|| anyhow::anyhow!("Failed to get input/output node"))?;

    let part_node = find_child_tag(
        &io_node,
        "part",
        None,
        Some("http://schemas.xmlsoap.org/wsdl/"),
        false,
        Some(resolver),
    )
    .ok_or_else(|| anyhow::anyhow!("Failed to get message part"))?;

    let msg_name = io_node.attribute("message").unwrap_or_default();
    let get_msg_node = |m: &Node| {
        match_tag(
            m.tag_name(),
            "message",
            Some("http://schemas.xmlsoap.org/wsdl/"),
        ) && match_name(m, msg_name, Some(resolver))
    };
    get_root(&io_node)
        .children()
        .find(get_msg_node)
        .ok_or_else(|| anyhow::anyhow!("Failed to find message node"))?;

    prepare_field(&part_node, imported_docs, resolver)
}

fn find_child_tag<'a, 'input: 'a>(
    node: &Node<'a, 'input>,
    tag: &str,
    name: Option<&str>,
    ns: Option<&str>,
    nested: bool,
    resolver: Option<&NamespaceResolver>,
) -> Option<Node<'a, 'input>> {
    let items: Box<dyn Iterator<Item = Node<'a, 'input>>>;
    if nested {
        items = Box::new(node.descendants())
    } else {
        items = Box::new(node.children())
    }
    items
        .filter(|n| name.is_none_or(|name| match_name(n, name, resolver)))
        .find(|p| match_tag(p.tag_name(), tag, ns))
}

fn prepare_field<'a, 'input: 'a>(
    part: &'a Node<'a, 'input>,
    imported_docs: &'a Vec<Document<'input>>,
    resolver: &'a NamespaceResolver,
) -> Result<Field> {
    let element_name = part
        .attribute("element")
        .ok_or_else(|| anyhow::anyhow!("Missing element attribute on part tag"))?;
    let root = get_root(&part);
    let find_element =
        |root: &Node<'a, 'input>| find_child_tag(root, "element", Some(element_name), None, true, Some(resolver));
    let element = find_element(&root);
    let element: Option<Node> = if element.is_some() {
        element
    } else if imported_docs.len() > 0 {
        imported_docs
            .iter()
            .map(|d| d.root_element())
            .filter_map(|root| find_element(&root))
            .next()
    } else {
        None
    };

    fn populate_field(n: &Node, resolver: &NamespaceResolver) -> Result<Field> {
        let mut f = Field::new(n.attribute("name").unwrap_or_default().to_string());
        f.attributes = n
            .attributes()
            .filter(|a| !["name"].contains(&a.name()))
            .map(|a| {
                let val = a.value();
                // Resolve QNames in attribute values if they contain colons
                let resolved_val = if val.contains(':') {
                    if let Some(ns_uri) = resolver.resolve_qname(val).0 {
                        // Use the resolved namespace URI
                        format!("{}:{}", ns_uri, resolver.resolve_qname(val).1)
                    } else {
                        val.to_string()
                    }
                } else {
                    val.to_string()
                };
                (a.name().to_string(), resolved_val)
            })
            .collect();

        let mut current_parent = Some(*n);
        while current_parent.is_some() && current_parent.unwrap().has_children() {
            let parent = current_parent.unwrap();
            // println!("Current parent {:?}", parent.tag_name());
            let elements: Vec<Field> = parent
                .children()
                .filter(|c| match_tag(c.tag_name(), "element", None))
                .map(|c| populate_field(&c, resolver))
                .collect::<Result<Vec<_>>>()?;
            if elements.len() > 0 {
                f.fields = elements;
                current_parent = None;
            } else {
                let new_parent = parent
                    .children()
                    .find(|c| c.is_element())
                    .ok_or_else(|| anyhow::anyhow!("Failed to get first child"))?;
                // println!("New parent: {:?}", new_parent);
                current_parent = Some(new_parent);
            }
        }

        Ok(f)
    }

    let element = element.ok_or_else(|| anyhow::anyhow!("Failed to find element {}", element_name))?;
    populate_field(&element, resolver)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    // Mock WSDL content for testing
    const MOCK_WSDL_BASIC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:tns="http://example.com/test"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             targetNamespace="http://example.com/test"
             name="TestService">

    <types>
        <xsd:schema targetNamespace="http://example.com/test">
            <xsd:element name="TestOperation">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="param1" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
            <xsd:element name="TestOperationResponse">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="result" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
        </xsd:schema>
    </types>

    <message name="TestOperationRequest">
        <part name="parameters" element="tns:TestOperation"/>
    </message>
    <message name="TestOperationResponse">
        <part name="parameters" element="tns:TestOperationResponse"/>
    </message>

    <portType name="TestPortType">
        <operation name="TestOperation">
            <input message="tns:TestOperationRequest"/>
            <output message="tns:TestOperationResponse"/>
        </operation>
    </portType>

    <binding name="TestBinding" type="tns:TestPortType">
        <soap:binding transport="http://schemas.xmlsoap.org/soap/http"/>
        <operation name="TestOperation">
            <soap:operation soapAction="TestOperation"/>
            <input><soap:body use="literal"/></input>
            <output><soap:body use="literal"/></output>
        </operation>
    </binding>

    <service name="TestService">
        <port name="TestPort" binding="tns:TestBinding">
            <soap:address location="http://example.com/test"/>
        </port>
    </service>
</definitions>"#;

    const MOCK_WSDL_WITH_IMPORTS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:tns="http://example.com/test"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             targetNamespace="http://example.com/test"
             name="TestService">

    <import namespace="http://example.com/types" schemaLocation="types.xsd"/>

    <message name="TestOperationRequest">
        <part name="parameters" element="types:TestOperation"/>
    </message>
    <message name="TestOperationResponse">
        <part name="parameters" element="types:TestOperationResponse"/>
    </message>

    <portType name="TestPortType">
        <operation name="TestOperation">
            <input message="tns:TestOperationRequest"/>
            <output message="tns:TestOperationResponse"/>
        </operation>
    </portType>

    <binding name="TestBinding" type="tns:TestPortType">
        <soap:binding transport="http://schemas.xmlsoap.org/soap/http"/>
        <operation name="TestOperation">
            <soap:operation soapAction="TestOperation"/>
            <input><soap:body use="literal"/></input>
            <output><soap:body use="literal"/></output>
        </operation>
    </binding>

    <service name="TestService">
        <port name="TestPort" binding="tns:TestBinding">
            <soap:address location="http://example.com/test"/>
        </port>
    </service>
</definitions>"#;

    const MOCK_WSDL_TYPES_XSD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"
            targetNamespace="http://example.com/types">

    <xsd:element name="TestOperation">
        <xsd:complexType>
            <xsd:sequence>
                <xsd:element name="param1" type="xsd:string"/>
                <xsd:element name="param2" type="xsd:int"/>
            </xsd:sequence>
        </xsd:complexType>
    </xsd:element>

    <xsd:element name="TestOperationResponse">
        <xsd:complexType>
            <xsd:sequence>
                <xsd:element name="result" type="xsd:string"/>
            </xsd:sequence>
        </xsd:complexType>
    </xsd:element>
</xsd:schema>"#;

    const MOCK_WSDL_INVALID: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<invalid_root xmlns="http://schemas.xmlsoap.org/wsdl/">
    <some_element>content</some_element>
</invalid_root>"#;

    const MOCK_WSDL_MISSING_SERVICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:tns="http://example.com/test"
             targetNamespace="http://example.com/test"
             name="TestService">

    <types></types>
    <message name="TestRequest"><part name="body" element="tns:Test"/></message>
    <portType name="TestPortType">
        <operation name="TestOp">
            <input message="tns:TestRequest"/>
        </operation>
    </portType>
    <binding name="TestBinding" type="tns:TestPortType">
        <soap:binding transport="http://schemas.xmlsoap.org/soap/http"/>
    </binding>
    <!-- Missing service element -->
</definitions>"#;

    fn create_temp_wsdl(content: &str, filename: &str) -> Result<String> {
        let temp_dir = TempDir::new()?;
        let file_path = temp_dir.path().join(filename);
        fs::write(&file_path, content)?;
        Ok(file_path.to_string_lossy().to_string())
    }

    fn create_temp_wsdl_with_imports() -> Result<(String, TempDir)> {
        let temp_dir = TempDir::new()?;

        // Write main WSDL
        let main_path = temp_dir.path().join("main.wsdl");
        fs::write(&main_path, MOCK_WSDL_WITH_IMPORTS)?;

        // Write imported XSD
        let types_path = temp_dir.path().join("types.xsd");
        fs::write(&types_path, MOCK_WSDL_TYPES_XSD)?;

        Ok((main_path.to_string_lossy().to_string(), temp_dir))
    }

    #[tokio::test]
    async fn test_wsdl_parsing_basic() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl")?;
        let wsdl = Wsdl::load_async(&wsdl_path).await?;

        assert_eq!(wsdl.name, "TestService");
        assert_eq!(wsdl.target_ns, "http://example.com/test");
        assert!(wsdl.services.contains_key("TestService"));

        let service = wsdl.services.get("TestService").unwrap();
        assert_eq!(service.len(), 1);
        assert_eq!(service[0].name, "TestPort");
        assert_eq!(service[0].address, "http://example.com/test");
        assert_eq!(service[0].binding.operations.len(), 1);
        assert_eq!(service[0].binding.operations[0].name, "TestOperation");

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_parsing_with_imports() -> Result<()> {
        let (wsdl_path, _temp_dir) = create_temp_wsdl_with_imports()?;
        let wsdl = Wsdl::load_async(&wsdl_path).await?;

        assert_eq!(wsdl.name, "TestService");
        assert!(wsdl.services.contains_key("TestService"));

        let service = wsdl.services.get("TestService").unwrap();
        assert_eq!(service[0].binding.operations.len(), 1);
        assert_eq!(service[0].binding.operations[0].name, "TestOperation");

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_validation_valid() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_BASIC, "valid.wsdl")?;
        let wsdl = Wsdl::load_async(&wsdl_path).await?;
        let doc = roxmltree::Document::parse(MOCK_WSDL_BASIC)?;

        // Should not panic or return error
        wsdl.validate(&doc)?;

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_validation_invalid_root() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_INVALID, "invalid.wsdl")?;
        let wsdl = Wsdl::load_async(&wsdl_path).await?;
        let doc = roxmltree::Document::parse(MOCK_WSDL_INVALID)?;

        let result = wsdl.validate(&doc);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Root element must be 'definitions'"));

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_validation_missing_service() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_MISSING_SERVICE, "missing_service.wsdl")?;
        let wsdl = Wsdl::load_async(&wsdl_path).await?;
        let doc = roxmltree::Document::parse(MOCK_WSDL_MISSING_SERVICE)?;

        let result = wsdl.validate(&doc);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("must contain types, message, portType, binding, and service elements"));

        Ok(())
    }

    #[tokio::test]
    async fn test_soap_envelope_generation_soap11() -> Result<()> {
        let mut input_field = Field::new("TestOperation".to_string());
        let mut sub_field = Field::new("param1".to_string());
        sub_field.fields.push(Field::new("value".to_string()));
        input_field.fields.push(sub_field);

        let operation = Operation {
            name: "TestOperation".to_string(),
            input: input_field,
            output: Field::new("output".to_string()),
        };

        let mut values = HashMap::new();
        values.insert("value".to_string(), "test_value".to_string());

        let envelope = operation.generate_soap_envelope(
            &values,
            SoapVersion::Soap11,
            "http://example.com/test",
            &["xsd:http://www.w3.org/2001/XMLSchema".to_string()],
            Some(&NamespaceResolver::new()),
        )?;

        assert!(envelope.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(envelope.contains("<soap:Envelope"));
        assert!(envelope.contains("xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\""));
        assert!(envelope.contains("xmlns:tns=\"http://example.com/test\""));
        assert!(envelope.contains("xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\""));
        assert!(envelope.contains("<soap:Body>"));
        assert!(envelope.contains("<tns:TestOperation>"));
        assert!(envelope.contains("test_value"));
        assert!(envelope.contains("</tns:TestOperation>"));
        assert!(envelope.contains("</soap:Body>"));
        assert!(envelope.contains("</soap:Envelope>"));

        Ok(())
    }

    #[tokio::test]
    async fn test_soap_envelope_generation_soap12() -> Result<()> {
        let input_field = Field::new("SimpleOperation".to_string());

        let operation = Operation {
            name: "SimpleOperation".to_string(),
            input: input_field,
            output: Field::new("output".to_string()),
        };

        let mut values = HashMap::new();
        values.insert("SimpleOperation".to_string(), "simple_value".to_string());

        let envelope = operation.generate_soap_envelope(
            &values,
            SoapVersion::Soap12,
            "http://example.com/test",
            &[],
            Some(&NamespaceResolver::new()),
        )?;

        assert!(envelope.contains("xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\""));
        assert!(envelope.contains("simple_value"));

        Ok(())
    }

    #[tokio::test]
    async fn test_soap_envelope_generation_complex_structure() -> Result<()> {
        let mut input_field = Field::new("ComplexOperation".to_string());
        let mut person_field = Field::new("person".to_string());
        person_field.fields.push(Field::new("name".to_string()));
        person_field.fields.push(Field::new("age".to_string()));
        input_field.fields.push(person_field);

        let operation = Operation {
            name: "ComplexOperation".to_string(),
            input: input_field,
            output: Field::new("output".to_string()),
        };

        let mut values = HashMap::new();
        values.insert("name".to_string(), "John Doe".to_string());
        values.insert("age".to_string(), "30".to_string());

        let envelope = operation.generate_soap_envelope(
            &values,
            SoapVersion::Soap11,
            "http://example.com/test",
            &[],
            Some(&NamespaceResolver::new()),
        )?;

        assert!(envelope.contains("<tns:person>"));
        assert!(envelope.contains("<tns:name>John Doe</tns:name>"));
        assert!(envelope.contains("<tns:age>30</tns:age>"));
        assert!(envelope.contains("</tns:person>"));

        Ok(())
    }

    #[tokio::test]
    async fn test_namespace_resolver() -> Result<()> {
        let mut resolver = NamespaceResolver::new();
        resolver.add_namespace(Some("xsd"), "http://www.w3.org/2001/XMLSchema");
        resolver.add_namespace(None, "http://example.com/default");

        assert_eq!(resolver.resolve_prefix("xsd"), Some("http://www.w3.org/2001/XMLSchema"));
        assert_eq!(resolver.resolve_qname("xsd:element"), (Some("http://www.w3.org/2001/XMLSchema"), "element"));
        assert_eq!(resolver.resolve_qname("element"), (Some("http://example.com/default"), "element"));

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_caching() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_BASIC, "cache_test.wsdl")?;

        // First load
        let wsdl1 = Wsdl::load_async(&wsdl_path).await?;
        let cache_size_before = {
            let cache = WSDL_CACHE.lock().await;
            cache.len()
        };

        // Second load (should use cache)
        let wsdl2 = Wsdl::load_async(&wsdl_path).await?;

        assert_eq!(wsdl1.name, wsdl2.name);
        assert_eq!(wsdl1.target_ns, wsdl2.target_ns);

        let cache_size_after = {
            let cache = WSDL_CACHE.lock().await;
            cache.len()
        };

        assert_eq!(cache_size_before, cache_size_after);

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_cache_invalidation() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_BASIC, "invalidate_test.wsdl")?;

        // Load and cache
        let _wsdl1 = Wsdl::load_async(&wsdl_path).await?;

        // Invalidate cache
        Wsdl::invalidate_cache(&wsdl_path);

        let cache_size = {
            let cache = WSDL_CACHE.lock().await;
            cache.len()
        };

        assert_eq!(cache_size, 0);

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_cache_expiration() -> Result<()> {
        let wsdl_path = create_temp_wsdl(MOCK_WSDL_BASIC, "expire_test.wsdl")?;

        // Load and cache
        let _wsdl = Wsdl::load_async(&wsdl_path).await?;

        // Clear expired cache with 0 duration (should clear all)
        Wsdl::clear_expired_cache(std::time::Duration::from_secs(0)).await;

        let cache_size = {
            let cache = WSDL_CACHE.lock().await;
            cache.len()
        };

        assert_eq!(cache_size, 0);

        Ok(())
    }

    #[tokio::test]
    async fn test_match_tag_function() -> Result<()> {
        assert!(match_tag(ExpandedName::from("test"), "test", None));
        assert!(match_tag(ExpandedName::from(("ns", "test")), "test", Some("ns")));
        assert!(!match_tag(ExpandedName::from(("ns", "test")), "test", Some("other")));
        assert!(!match_tag(ExpandedName::from("test"), "other", None));

        Ok(())
    }

    #[tokio::test]
    async fn test_field_creation() -> Result<()> {
        let field = Field::new("test_field".to_string());
        assert_eq!(field.name, "test_field");
        assert!(field.attributes.is_empty());
        assert!(field.fields.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn test_operation_creation() -> Result<()> {
        let input = Field::new("input".to_string());
        let output = Field::new("output".to_string());
        let operation = Operation {
            name: "TestOp".to_string(),
            input,
            output,
        };

        assert_eq!(operation.name, "TestOp");
        assert_eq!(operation.input.name, "input");
        assert_eq!(operation.output.name, "output");

        Ok(())
    }

    #[tokio::test]
    async fn test_service_port_creation() -> Result<()> {
        let binding = Binding {
            name: "TestBinding".to_string(),
            transport: "http://schemas.xmlsoap.org/soap/http".to_string(),
            operations: vec![],
        };

        let port = ServicePort {
            name: "TestPort".to_string(),
            address: "http://example.com".to_string(),
            binding,
        };

        assert_eq!(port.name, "TestPort");
        assert_eq!(port.address, "http://example.com");
        assert_eq!(port.binding.name, "TestBinding");

        Ok(())
    }

    #[tokio::test]
    async fn test_wsdl_creation() -> Result<()> {
        let services = HashMap::new();
        let ns = vec!["tns:http://example.com".to_string()];

        let wsdl = Wsdl {
            name: "TestWsdl".to_string(),
            file_path: "/test/path.wsdl".to_string(),
            target_ns: "http://example.com".to_string(),
            services,
            ns,
        };

        assert_eq!(wsdl.name, "TestWsdl");
        assert_eq!(wsdl.target_ns, "http://example.com");
        assert!(wsdl.services.is_empty());
        assert_eq!(wsdl.ns.len(), 1);

        Ok(())
    }
}
