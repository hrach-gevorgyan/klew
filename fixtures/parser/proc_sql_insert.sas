/* insert into, both from a select and from literal values, plus a create
   table with an explicit column definition and a delete. The insert target
   is a write; the select source is a read. */

proc sql;

   create table work.ae_summary
      (trt01p   char(40),
       aesev    char(10),
       n        num);

   insert into work.ae_summary
      select trt01p, aesev, count(*) as n
        from adam.adae
       where trtemfl = "Y"
       group by trt01p, aesev;

   insert into work.ae_summary
      values ("Total", "ALL", 0);

   delete from work.ae_summary
    where n = 0;

   update work.ae_summary
      set n = 0
    where n = .;

quit;
