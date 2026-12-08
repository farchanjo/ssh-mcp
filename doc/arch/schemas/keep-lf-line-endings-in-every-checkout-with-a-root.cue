// DDD role: ValueObject

package schemas

// #AttributeRule is one .gitattributes pattern and its eol handling.
// DDD role: ValueObject
#AttributeRule: {
    pattern: string & !=""
    rule:    "text=auto eol=lf" | "binary"
}

// #AttributePlan is the measured rule list.
// DDD role: ValueObject
#AttributePlan: [...#AttributeRule]
